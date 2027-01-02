//! Hidden 780x540 real-time Debug Console streaming redacted core/mihomo/helper/client logs.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gtk4::glib;
use gtk4::prelude::*;
use gtk4::{
    self as gtk, Align, Box as GtkBox, Button, DropDown, Entry, Label, Orientation, PolicyType,
    ScrolledWindow, TextTag, TextView, WrapMode,
};
use libadwaita as adw;
use libadwaita::prelude::*;

use crate::l10n::L10nKey;
use crate::protocol::{ByteFormat, LogEntry, RuntimeStats};
use crate::ui::main_window::copy_to_clipboard;
use crate::ui::state::AppStore;

const MAX_DISPLAY_ENTRIES: usize = 1500;
const LEVELS: [&str; 4] = ["debug", "info", "warn", "error"];
const SOURCES: [&str; 4] = ["core", "mihomo", "helper", "client"];

pub struct DebugConsoleWindow {
    pub window: adw::Window,
    store: Rc<AppStore>,
    poll_source: Rc<RefCell<Option<glib::SourceId>>>,
    paused: Rc<Cell<bool>>,
}

impl DebugConsoleWindow {
    pub fn new(parent: &adw::ApplicationWindow, store: Rc<AppStore>) -> Self {
        let window = adw::Window::builder()
            .title("Debug Console")
            .transient_for(parent)
            .default_width(780)
            .default_height(540)
            .width_request(560)
            .height_request(360)
            .hide_on_close(true)
            .build();
        window.add_css_class("chaka-window");

        let root = GtkBox::new(Orientation::Vertical, 8);
        root.set_margin_start(12);
        root.set_margin_end(12);
        root.set_margin_bottom(12);
        window.set_content(Some(&root));

        let header = adw::HeaderBar::new();
        header.add_css_class("chaka-headerbar");
        let title_box = GtkBox::new(Orientation::Horizontal, 8);
        let title_lbl = Label::new(Some("Debug Console"));
        title_lbl.add_css_class("chaka-sheet-title");
        let state_pill = Label::new(Some("Live"));
        state_pill.add_css_class("chaka-pill-live");
        state_pill.set_valign(Align::Center);
        title_box.append(&title_lbl);
        title_box.append(&state_pill);
        header.set_title_widget(Some(&title_box));

        let pause_btn = Button::with_label("Pause");
        pause_btn.add_css_class("chaka-btn-secondary");
        let copy_btn = Button::with_label("Copy");
        copy_btn.add_css_class("chaka-btn-secondary");
        let clear_btn = Button::with_label("Clear");
        clear_btn.add_css_class("chaka-btn-danger");
        header.pack_end(&clear_btn);
        header.pack_end(&copy_btn);
        header.pack_end(&pause_btn);
        root.append(&header);

        // RuntimeStats strip
        let stats_lbl = Label::new(Some("—"));
        stats_lbl.add_css_class("chaka-stat-bar");
        stats_lbl.set_halign(Align::Fill);
        stats_lbl.set_xalign(0.0);
        stats_lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
        stats_lbl.set_selectable(true);
        root.append(&stats_lbl);

        // Filter row
        let filter_row = GtkBox::new(Orientation::Horizontal, 8);
        let level_dd = DropDown::from_strings(&["All", "debug", "info", "warn", "error"]);
        let source_dd = DropDown::from_strings(&["All sources", "core", "mihomo", "helper", "client"]);
        let search_entry = Entry::new();
        search_entry.add_css_class("chaka-entry");
        search_entry.set_hexpand(true);
        search_entry.set_placeholder_text(Some("Filter logs…"));

        let core_lvl_lbl = Label::new(Some("Core level"));
        core_lvl_lbl.add_css_class("chaka-caption");
        let core_lvl_dd = DropDown::from_strings(&LEVELS);
        core_lvl_dd.set_selected(2); // "warn"

        filter_row.append(&level_dd);
        filter_row.append(&source_dd);
        filter_row.append(&search_entry);
        filter_row.append(&core_lvl_lbl);
        filter_row.append(&core_lvl_dd);
        root.append(&filter_row);

        // Monospace log view
        let scroller = ScrolledWindow::builder()
            .hscrollbar_policy(PolicyType::Automatic)
            .vscrollbar_policy(PolicyType::Automatic)
            .vexpand(true)
            .hexpand(true)
            .build();
        scroller.add_css_class("chaka-log-scroller");

        let text_view = TextView::builder()
            .editable(false)
            .cursor_visible(false)
            .monospace(true)
            .wrap_mode(WrapMode::WordChar)
            .left_margin(8)
            .right_margin(8)
            .top_margin(6)
            .bottom_margin(6)
            .build();
        text_view.add_css_class("chaka-log-view");
        scroller.set_child(Some(&text_view));
        root.append(&scroller);

        let buffer = text_view.buffer();
        let tag_table = buffer.tag_table();
        let mk_tag = |name: &str, color: &str| {
            let tag = TextTag::builder().name(name).foreground(color).build();
            tag_table.add(&tag);
        };
        mk_tag("time", "#808CA6");
        mk_tag("debug", "#808CA6");
        mk_tag("info", "#6E96E8");
        mk_tag("warn", "#F0B429");
        mk_tag("error", "#EF7A82");
        mk_tag("src-client", "#41D1E0");
        mk_tag("src-core", "#A6B2C8");
        mk_tag("msg", "#D8E0F0");

        let paused = Rc::new(Cell::new(false));
        let syncing = Rc::new(Cell::new(false));
        let poll_source: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
        let last_filtered_text = Rc::new(RefCell::new(String::new()));

        let render_logs = {
            let store = Rc::clone(&store);
            let buffer = buffer.clone();
            let scroller = scroller.clone();
            let level_dd = level_dd.clone();
            let source_dd = source_dd.clone();
            let search_entry = search_entry.clone();
            let paused = Rc::clone(&paused);
            let last_txt = Rc::clone(&last_filtered_text);
            Rc::new(move || {
                let l10n = store.l10n();
                let (mut entries, dropped, stats) = {
                    let d = store.data.borrow();
                    (d.debug_server_entries.clone(), d.debug_dropped, d.debug_stats.clone())
                };
                entries.extend(store.client_logs.snapshot());
                entries.sort_by(|a, b| a.time.cmp(&b.time).then_with(|| a.seq.cmp(&b.seq)));
                if entries.len() > MAX_DISPLAY_ENTRIES {
                    let excess = entries.len() - MAX_DISPLAY_ENTRIES;
                    entries.drain(0..excess);
                }

                let lvl_filter = match level_dd.selected() {
                    1 => Some("debug"),
                    2 => Some("info"),
                    3 => Some("warn"),
                    4 => Some("error"),
                    _ => None,
                };
                let src_filter = match source_dd.selected() {
                    1 => Some("core"),
                    2 => Some("mihomo"),
                    3 => Some("helper"),
                    4 => Some("client"),
                    _ => None,
                };
                let needle = search_entry.text().trim().to_ascii_lowercase();

                let filtered: Vec<&LogEntry> = entries
                    .iter()
                    .filter(|e| {
                        if let Some(lf) = lvl_filter {
                            if !e.level.eq_ignore_ascii_case(lf) {
                                return false;
                            }
                        }
                        if let Some(sf) = src_filter {
                            if !e.source.eq_ignore_ascii_case(sf) {
                                return false;
                            }
                        }
                        if !needle.is_empty() {
                            let hay = format!("{} {} {} {}", e.time, e.level, e.source, e.message)
                                .to_ascii_lowercase();
                            if !hay.contains(&needle) {
                                return false;
                            }
                        }
                        true
                    })
                    .collect();

                buffer.set_text("");
                let mut plain = String::new();
                if filtered.is_empty() {
                    let mut iter = buffer.end_iter();
                    buffer.insert_with_tags_by_name(
                        &mut iter,
                        l10n.text(L10nKey::DebugNoLogs),
                        &["time"],
                    );
                } else {
                    for (idx, e) in filtered.iter().enumerate() {
                        if idx > 0 {
                            let mut iter = buffer.end_iter();
                            buffer.insert(&mut iter, "\n");
                            plain.push('\n');
                        }
                        let ts = e.time.get(11..23).unwrap_or(&e.time);
                        let lvl_tag = match e.level.to_ascii_lowercase().as_str() {
                            "debug" => "debug",
                            "warn" | "warning" => "warn",
                            "error" | "err" => "error",
                            _ => "info",
                        };
                        let src_tag = if e.source == "client" || e.source == "helper" {
                            "src-client"
                        } else {
                            "src-core"
                        };
                        let lvl_padded = format!("{:<5}", e.level.to_ascii_uppercase());
                        let src_padded = format!("{:<6}", e.source);

                        let mut iter = buffer.end_iter();
                        buffer.insert_with_tags_by_name(&mut iter, ts, &["time"]);
                        buffer.insert(&mut iter, " ");
                        buffer.insert_with_tags_by_name(&mut iter, &lvl_padded, &[lvl_tag]);
                        buffer.insert(&mut iter, " [");
                        buffer.insert_with_tags_by_name(&mut iter, &src_padded, &[src_tag]);
                        buffer.insert(&mut iter, "] ");
                        buffer.insert_with_tags_by_name(&mut iter, &e.message, &["msg"]);

                        plain.push_str(&format!("{ts} {lvl_padded} [{src_padded}] {}", e.message));
                    }
                }
                *last_txt.borrow_mut() = plain;

                let _ = (dropped, stats);
                if !paused.get() {
                    let adj = scroller.vadjustment();
                    glib::idle_add_local_once(move || {
                        adj.set_value((adj.upper() - adj.page_size()).max(0.0));
                    });
                }
            })
        };

        // Wire controls
        {
            let p = Rc::clone(&paused);
            let pill = state_pill.clone();
            let pb = pause_btn.clone();
            let st = Rc::clone(&store);
            let ren = Rc::clone(&render_logs);
            pause_btn.connect_clicked(move |_| {
                let next = !p.get();
                p.set(next);
                let l = st.l10n();
                pill.remove_css_class("chaka-pill-live");
                pill.remove_css_class("chaka-pill-paused");
                if next {
                    pill.set_text(l.text(L10nKey::DebugPaused));
                    pill.add_css_class("chaka-pill-paused");
                    pb.set_label(l.text(L10nKey::DebugResume));
                } else {
                    pill.set_text(l.text(L10nKey::DebugLive));
                    pill.add_css_class("chaka-pill-live");
                    pb.set_label(l.text(L10nKey::DebugPause));
                    ren();
                }
            });
        }
        {
            let txt = Rc::clone(&last_filtered_text);
            let cb = copy_btn.clone();
            let st = Rc::clone(&store);
            copy_btn.connect_clicked(move |_| {
                copy_to_clipboard(&txt.borrow());
                let l = st.l10n();
                cb.set_label(l.text(L10nKey::DebugCopied));
                let cb_w = cb.downgrade();
                let st_w = Rc::downgrade(&st);
                glib::timeout_add_local_once(Duration::from_millis(1500), move || {
                    if let (Some(btn), Some(s)) = (cb_w.upgrade(), st_w.upgrade()) {
                        btn.set_label(s.l10n().text(L10nKey::DebugCopyLogs));
                    }
                });
            });
        }
        {
            let st = Rc::clone(&store);
            clear_btn.connect_clicked(move |_| st.clear_all_logs());
        }
        {
            let ren = Rc::clone(&render_logs);
            level_dd.connect_selected_notify(move |_| ren());
        }
        {
            let ren = Rc::clone(&render_logs);
            source_dd.connect_selected_notify(move |_| ren());
        }
        {
            let ren = Rc::clone(&render_logs);
            search_entry.connect_changed(move |_| ren());
        }
        {
            let st = Rc::clone(&store);
            let sync = Rc::clone(&syncing);
            core_lvl_dd.connect_selected_notify(move |dd| {
                if sync.get() {
                    return;
                }
                let lvl = LEVELS
                    .get(dd.selected() as usize)
                    .copied()
                    .unwrap_or("warn");
                st.set_core_log_level(lvl.to_string());
            });
        }

        // Stop polling and reset core level to "warn" on close/hide
        {
            let st = Rc::clone(&store);
            let ps = Rc::clone(&poll_source);
            let win_w = window.downgrade();
            window.connect_close_request(move |_| {
                st.data.borrow_mut().debug_open = false;
                if let Some(id) = ps.borrow_mut().take() {
                    id.remove();
                }
                st.reset_core_log_level_silent();
                if let Some(w) = win_w.upgrade() {
                    w.set_visible(false);
                }
                glib::Propagation::Stop
            });
        }

        // Store listener updates labels, stats bar, core level dropdown, and logs when open
        let win_c = window.clone();
        {
            let st = Rc::clone(&store);
            let paused = Rc::clone(&paused);
            let syncing = Rc::clone(&syncing);
            let ren = Rc::clone(&render_logs);
            store.add_listener(move || {
                syncing.set(true);
                let l10n = st.l10n();
                title_lbl.set_text(l10n.text(L10nKey::DebugConsoleTitle));
                win_c.set_title(Some(l10n.text(L10nKey::DebugConsoleTitle)));
                let is_paused = paused.get();
                state_pill.set_text(if is_paused {
                    l10n.text(L10nKey::DebugPaused)
                } else {
                    l10n.text(L10nKey::DebugLive)
                });
                pause_btn.set_label(if is_paused {
                    l10n.text(L10nKey::DebugResume)
                } else {
                    l10n.text(L10nKey::DebugPause)
                });
                clear_btn.set_label(l10n.text(L10nKey::DebugClear));
                search_entry.set_placeholder_text(Some(l10n.text(L10nKey::DebugSearchPlaceholder)));
                core_lvl_lbl.set_text(l10n.text(L10nKey::DebugLogLevel));

                let (open, stats, dropped, core_lvl) = {
                    let d = st.data.borrow();
                    (
                        d.debug_open,
                        d.debug_stats.clone(),
                        d.debug_dropped,
                        d.debug_core_level.clone(),
                    )
                };

                let prev_lvl = level_dd.selected();
                let lvl_model = gtk::StringList::new(&[
                    l10n.text(L10nKey::DebugAllLevels),
                    "debug",
                    "info",
                    "warn",
                    "error",
                ]);
                level_dd.set_model(Some(&lvl_model));
                level_dd.set_selected(prev_lvl);

                let prev_src = source_dd.selected();
                let src_model = gtk::StringList::new(&[
                    l10n.text(L10nKey::DebugAllSources),
                    SOURCES[0],
                    SOURCES[1],
                    SOURCES[2],
                    SOURCES[3],
                ]);
                source_dd.set_model(Some(&src_model));
                source_dd.set_selected(prev_src);

                if let Some(pos) = LEVELS.iter().position(|l| l.eq_ignore_ascii_case(&core_lvl)) {
                    core_lvl_dd.set_selected(pos as u32);
                }
                syncing.set(false);

                if !open {
                    return;
                }
                stats_lbl.set_text(&format_runtime_stats(stats.as_ref(), dropped));
                ren();
            });
        }

        Self {
            window,
            store,
            poll_source,
            paused,
        }
    }

    pub fn open(&self) {
        self.store.data.borrow_mut().debug_open = true;
        self.window.present();

        let after_seq = {
            let seq = self.store.data.borrow().debug_next_seq;
            if seq > 0 { Some(seq) } else { None }
        };
        self.store.tail_logs(after_seq, 200);
        self.store.notify();

        if self.poll_source.borrow().is_none() {
            let st_w = Rc::downgrade(&self.store);
            let p_w = Rc::downgrade(&self.paused);
            let src_id = glib::timeout_add_local(Duration::from_secs(1), move || {
                let (Some(st), Some(paused)) = (st_w.upgrade(), p_w.upgrade()) else {
                    return glib::ControlFlow::Break;
                };
                if !st.data.borrow().debug_open {
                    return glib::ControlFlow::Break;
                }
                if !paused.get() {
                    let seq = st.data.borrow().debug_next_seq;
                    let after = if seq > 0 { Some(seq) } else { None };
                    st.tail_logs(after, 200);
                }
                glib::ControlFlow::Continue
            });
            *self.poll_source.borrow_mut() = Some(src_id);
        }
    }

    pub fn stop(&self) {
        self.store.data.borrow_mut().debug_open = false;
        if let Some(id) = self.poll_source.borrow_mut().take() {
            id.remove();
        }
    }
}

fn format_runtime_stats(stats: Option<&RuntimeStats>, dropped: u64) -> String {
    let Some(s) = stats else {
        return if dropped > 0 {
            format!("dropped: {dropped}")
        } else {
            "—".to_string()
        };
    };
    let mut line = format!(
        "Core {} · PID {} · Up {}s · Heap {}/{} · Goroutines {} · Conns {} · ↑{} ↓{}",
        s.core_version,
        s.pid,
        s.uptime_seconds,
        ByteFormat::human(s.heap_alloc_bytes),
        ByteFormat::human(s.heap_sys_bytes),
        s.goroutines,
        s.connections,
        ByteFormat::human(s.upload_bytes),
        ByteFormat::human(s.download_bytes),
    );
    if dropped > 0 {
        line.push_str(&format!(" · dropped {dropped}"));
    }
    line
}
