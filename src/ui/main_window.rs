//! Primary 396x640 Obsidian Indigo window hosting Loading, Error, Sign-In, and Dashboard views.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::gdk::{Key, ModifierType};
use gtk4::prelude::*;
use gtk4::{
    self as gtk, Align, Box as GtkBox, Button, Entry, EventControllerKey, GestureClick, Label,
    Orientation, PolicyType, Popover, ProgressBar, ScrolledWindow, Spinner, Stack,
    StackTransitionType,
};
use libadwaita as adw;
use libadwaita::prelude::*;

use crate::l10n::L10nKey;
use crate::latency;
use crate::platform;
use crate::protocol::{
    NodeGroup, ProxyMode, SettingsTabId, StateSnapshot, TailnetDriver, TailnetProfile, TrayState,
    TunnelMode, UpdateInfo, UpdateStatus,
};
use crate::ui::state::AppStore;
use crate::ui::theme::{build_chakana_emblem, build_daily_activity_strip};
use crate::updater::{self, AppUpdateStage};

pub struct MainWindow {
    pub window: adw::ApplicationWindow,
}

impl MainWindow {
    pub fn new(app: &adw::Application, store: Rc<AppStore>) -> Self {
        let window = adw::ApplicationWindow::builder()
            .application(app)
            .title("Chaka")
            .default_width(396)
            .default_height(640)
            .width_request(360)
            .height_request(540)
            .build();
        window.add_css_class("chaka-window");

        let root = GtkBox::new(Orientation::Vertical, 0);
        window.set_content(Some(&root));

        // Subtle draggable top bar (36px) with status dot, account name, toast, and settings gear.
        let handle = gtk::WindowHandle::new();
        let topbar = GtkBox::new(Orientation::Horizontal, 8);
        topbar.add_css_class("chaka-topbar");

        let status_dot = GtkBox::new(Orientation::Horizontal, 0);
        status_dot.set_size_request(8, 8);
        status_dot.set_valign(Align::Center);
        status_dot.add_css_class("chaka-dot");
        status_dot.add_css_class("chaka-dot-off");
        topbar.append(&status_dot);

        let account_lbl = Label::new(Some("Chaka"));
        account_lbl.add_css_class("chaka-body");
        account_lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
        account_lbl.set_halign(Align::Start);
        account_lbl.set_hexpand(true);
        topbar.append(&account_lbl);

        let toast_lbl = Label::new(None);
        toast_lbl.add_css_class("chaka-caption");
        toast_lbl.add_css_class("chaka-glacier");
        toast_lbl.set_visible(false);
        topbar.append(&toast_lbl);

        let settings_btn = Button::from_icon_name("emblem-system-symbolic");
        settings_btn.add_css_class("chaka-btn-ghost");
        settings_btn.set_tooltip_text(Some("Settings"));
        {
            let store = Rc::clone(&store);
            settings_btn.connect_clicked(move |_| {
                store.request_open_settings(SettingsTabId::General);
            });
        }
        topbar.append(&settings_btn);
        handle.set_child(Some(&topbar));
        root.append(&handle);

        // Main stack: loading / error / signin / dashboard.
        let stack = Stack::new();
        stack.set_transition_type(StackTransitionType::Crossfade);
        stack.set_transition_duration(140);
        stack.set_vexpand(true);
        stack.set_hexpand(true);
        root.append(&stack);

        // --- Loading View ---
        let loading_box = GtkBox::new(Orientation::Vertical, 12);
        loading_box.set_valign(Align::Center);
        loading_box.set_halign(Align::Center);
        let spinner = Spinner::new();
        spinner.set_spinning(true);
        spinner.set_size_request(28, 28);
        let loading_lbl = Label::new(Some("Starting Chaka"));
        loading_lbl.add_css_class("chaka-meta");
        loading_box.append(&spinner);
        loading_box.append(&loading_lbl);
        stack.add_named(&loading_box, Some("loading"));

        // --- Error View ---
        let err_box = GtkBox::new(Orientation::Vertical, 10);
        err_box.set_valign(Align::Center);
        err_box.set_halign(Align::Center);
        err_box.set_margin_start(28);
        err_box.set_margin_end(28);
        let err_title = Label::new(Some("Could not reach service"));
        err_title.add_css_class("chaka-headline");
        let err_detail = Label::new(None);
        err_detail.add_css_class("chaka-meta");
        err_detail.set_wrap(true);
        err_detail.set_justify(gtk::Justification::Center);
        let retry_btn = Button::with_label("Retry");
        retry_btn.add_css_class("chaka-btn-primary");
        retry_btn.set_halign(Align::Center);
        {
            let store = Rc::clone(&store);
            retry_btn.connect_clicked(move |_| store.bootstrap());
        }
        err_box.append(&err_title);
        err_box.append(&err_detail);
        err_box.append(&retry_btn);
        stack.add_named(&err_box, Some("error"));

        // --- Sign-In View ---
        let signin_emblem_state = Rc::new(RefCell::new(TrayState::Off));
        let signin_box = GtkBox::new(Orientation::Vertical, 10);
        signin_box.set_valign(Align::Center);
        signin_box.set_margin_start(28);
        signin_box.set_margin_end(28);

        let signin_emblem = build_chakana_emblem(52, Rc::clone(&signin_emblem_state));
        signin_box.append(&signin_emblem);

        let wordmark = Label::new(Some("Chaka"));
        wordmark.add_css_class("chaka-title");
        wordmark.set_halign(Align::Center);
        signin_box.append(&wordmark);

        let signin_sub = Label::new(None);
        signin_sub.add_css_class("chaka-meta");
        signin_sub.set_halign(Align::Center);
        signin_sub.set_wrap(true);
        signin_sub.set_justify(gtk::Justification::Center);
        signin_box.append(&signin_sub);

        let field_lbl = Label::new(None);
        field_lbl.add_css_class("chaka-caption");
        field_lbl.set_halign(Align::Start);
        field_lbl.set_margin_top(10);
        signin_box.append(&field_lbl);

        let signin_entry = Entry::new();
        signin_entry.add_css_class("chaka-entry");
        signin_box.append(&signin_entry);

        let signin_actions = GtkBox::new(Orientation::Horizontal, 8);
        let paste_btn = Button::with_label("Paste");
        paste_btn.add_css_class("chaka-btn-secondary");
        let clear_btn = Button::with_label("Clear");
        clear_btn.add_css_class("chaka-btn-ghost");
        let spacer = GtkBox::new(Orientation::Horizontal, 0);
        spacer.set_hexpand(true);
        let continue_btn = Button::with_label("Continue");
        continue_btn.add_css_class("chaka-btn-primary");
        signin_actions.append(&paste_btn);
        signin_actions.append(&clear_btn);
        signin_actions.append(&spacer);
        signin_actions.append(&continue_btn);
        signin_box.append(&signin_actions);

        let signin_err = Label::new(None);
        signin_err.add_css_class("chaka-banner");
        signin_err.add_css_class("chaka-banner-error");
        signin_err.set_wrap(true);
        signin_err.set_visible(false);
        signin_box.append(&signin_err);

        let invite_hint = Label::new(None);
        invite_hint.add_css_class("chaka-caption");
        invite_hint.set_halign(Align::Center);
        invite_hint.set_margin_top(6);
        invite_hint.set_wrap(true);
        invite_hint.set_justify(gtk::Justification::Center);
        signin_box.append(&invite_hint);

        {
            let entry = signin_entry.clone();
            paste_btn.connect_clicked(move |_| {
                if let Some(display) = gtk::gdk::Display::default() {
                    let entry = entry.clone();
                    display.clipboard().read_text_async(
                        None::<&gtk::gio::Cancellable>,
                        move |res| {
                            if let Ok(Some(text)) = res {
                                entry.set_text(text.trim());
                            }
                        },
                    );
                }
            });
        }
        {
            let entry = signin_entry.clone();
            clear_btn.connect_clicked(move |_| entry.set_text(""));
        }
        {
            let store = Rc::clone(&store);
            let entry = signin_entry.clone();
            continue_btn.connect_clicked(move |_| {
                store.bind_account(entry.text().to_string());
            });
        }
        {
            let store = Rc::clone(&store);
            let entry = signin_entry.clone();
            signin_entry.connect_activate(move |_| {
                store.bind_account(entry.text().to_string());
            });
        }
        stack.add_named(&signin_box, Some("signin"));

        // --- Dashboard View ---
        let dash_root = GtkBox::new(Orientation::Vertical, 0);

        let dash_top = GtkBox::new(Orientation::Vertical, 8);
        dash_top.set_margin_start(14);
        dash_top.set_margin_end(14);
        dash_top.set_margin_top(8);
        dash_root.append(&dash_top);

        // Hero Deck
        let hero_card = GtkBox::new(Orientation::Horizontal, 10);
        hero_card.add_css_class("chaka-card");
        hero_card.set_margin_bottom(0);
        hero_card.set_valign(Align::Start);
        hero_card.set_margin_top(0);
        hero_card.set_size_request(-1, 62);
        let hero_inner = GtkBox::new(Orientation::Horizontal, 10);
        hero_inner.set_margin_start(10);
        hero_inner.set_margin_end(10);
        hero_inner.set_margin_top(9);
        hero_inner.set_margin_bottom(9);
        hero_inner.set_hexpand(true);

        let hero_emblem_state = Rc::new(RefCell::new(TrayState::Off));
        let hero_dial = build_chakana_emblem(42, Rc::clone(&hero_emblem_state));
        hero_inner.append(&hero_dial);

        let hero_text = GtkBox::new(Orientation::Vertical, 2);
        hero_text.set_hexpand(true);
        hero_text.set_valign(Align::Center);
        let hero_title_row = GtkBox::new(Orientation::Horizontal, 6);
        let hero_status = Label::new(None);
        hero_status.add_css_class("chaka-headline");
        hero_status.set_halign(Align::Start);
        let hero_tailnet_badge = Label::new(None);
        hero_tailnet_badge.add_css_class("chaka-caption");
        hero_tailnet_badge.add_css_class("chaka-glacier");
        hero_tailnet_badge.set_visible(false);
        hero_title_row.append(&hero_status);
        hero_title_row.append(&hero_tailnet_badge);
        let hero_sub = Label::new(None);
        hero_sub.add_css_class("chaka-meta");
        hero_sub.set_ellipsize(gtk::pango::EllipsizeMode::End);
        hero_sub.set_halign(Align::Start);
        hero_text.append(&hero_title_row);
        hero_text.append(&hero_sub);
        hero_inner.append(&hero_text);

        let hero_right = GtkBox::new(Orientation::Vertical, 2);
        hero_right.set_valign(Align::Center);
        hero_right.set_halign(Align::End);
        let hero_latency = Label::new(None);
        hero_latency.add_css_class("chaka-caption");
        hero_latency.add_css_class("chaka-tabular");
        hero_latency.set_halign(Align::End);
        let connect_btn = Button::with_label("Connect");
        connect_btn.add_css_class("chaka-btn-primary");
        {
            let store = Rc::clone(&store);
            connect_btn.connect_clicked(move |_| store.toggle_connection());
        }
        hero_right.append(&connect_btn);
        hero_right.append(&hero_latency);
        hero_inner.append(&hero_right);
        hero_card.append(&hero_inner);
        dash_top.append(&hero_card);

        // Priority Banner slot
        let banner_slot = GtkBox::new(Orientation::Vertical, 0);
        banner_slot.set_visible(false);
        dash_top.append(&banner_slot);

        // Quota + 14-day activity card
        let quota_card = GtkBox::new(Orientation::Vertical, 5);
        quota_card.add_css_class("chaka-card");
        let quota_inner = GtkBox::new(Orientation::Vertical, 5);
        quota_inner.set_margin_start(12);
        quota_inner.set_margin_end(10);
        quota_inner.set_margin_top(8);
        quota_inner.set_margin_bottom(8);
        let quota_head = GtkBox::new(Orientation::Horizontal, 6);
        let quota_val = Label::new(None);
        quota_val.add_css_class("chaka-headline");
        quota_val.add_css_class("chaka-tabular");
        quota_val.set_halign(Align::Start);
        let quota_pct = Label::new(None);
        quota_pct.add_css_class("chaka-caption");
        quota_pct.add_css_class("chaka-tabular");
        quota_pct.set_valign(Align::Baseline);
        quota_pct.set_hexpand(true);
        quota_pct.set_halign(Align::Start);
        let refresh_btn = Button::from_icon_name("view-refresh-symbolic");
        refresh_btn.add_css_class("chaka-btn-ghost");
        {
            let store = Rc::clone(&store);
            refresh_btn.connect_clicked(move |_| store.refresh_account());
        }
        quota_head.append(&quota_val);
        quota_head.append(&quota_pct);
        quota_head.append(&refresh_btn);
        quota_inner.append(&quota_head);

        let quota_bar = ProgressBar::new();
        quota_bar.add_css_class("chaka-quota");
        quota_inner.append(&quota_bar);

        let activity_slot = GtkBox::new(Orientation::Vertical, 0);
        quota_inner.append(&activity_slot);
        quota_card.append(&quota_inner);
        dash_top.append(&quota_card);

        // Smart Tailnet Row
        let tailnet_slot = GtkBox::new(Orientation::Vertical, 0);
        dash_top.append(&tailnet_slot);

        // Lines Header
        let lines_hdr = GtkBox::new(Orientation::Horizontal, 6);
        lines_hdr.set_margin_start(14);
        lines_hdr.set_margin_end(14);
        lines_hdr.set_margin_top(8);
        lines_hdr.set_margin_bottom(4);
        let lines_lbl = Label::new(Some("Lines"));
        lines_lbl.add_css_class("chaka-meta");
        lines_lbl.set_hexpand(true);
        lines_lbl.set_halign(Align::Start);
        let ping_btn = Button::with_label("Ping");
        ping_btn.add_css_class("chaka-btn-ghost");
        {
            let store = Rc::clone(&store);
            ping_btn.connect_clicked(move |_| store.test_delays(None));
        }
        lines_hdr.append(&lines_lbl);
        lines_hdr.append(&ping_btn);
        dash_root.append(&lines_hdr);

        // Scrollable Grouped Lines List
        let lines_scroll = ScrolledWindow::builder()
            .hscrollbar_policy(PolicyType::Never)
            .vscrollbar_policy(PolicyType::Automatic)
            .vexpand(true)
            .build();
        lines_scroll.set_margin_start(14);
        lines_scroll.set_margin_end(14);
        lines_scroll.set_margin_bottom(6);
        let lines_list = GtkBox::new(Orientation::Vertical, 8);
        lines_list.set_margin_bottom(6);
        lines_scroll.set_child(Some(&lines_list));
        dash_root.append(&lines_scroll);

        // Footer Bar: Smart|Global + System|TUN
        let footer = GtkBox::new(Orientation::Horizontal, 8);
        footer.add_css_class("chaka-footer");
        let mode_track = GtkBox::new(Orientation::Horizontal, 2);
        mode_track.add_css_class("chaka-seg-track");
        let smart_btn = Button::with_label("Smart");
        smart_btn.add_css_class("chaka-seg-btn");
        let global_btn = Button::with_label("Global");
        global_btn.add_css_class("chaka-seg-btn");
        mode_track.append(&smart_btn);
        mode_track.append(&global_btn);
        footer.append(&mode_track);

        let footer_spacer = GtkBox::new(Orientation::Horizontal, 0);
        footer_spacer.set_hexpand(true);
        footer.append(&footer_spacer);

        let tun_track = GtkBox::new(Orientation::Horizontal, 2);
        tun_track.add_css_class("chaka-seg-track");
        let sys_btn = Button::with_label("System");
        sys_btn.add_css_class("chaka-seg-btn");
        let tun_btn = Button::with_label("TUN");
        tun_btn.add_css_class("chaka-seg-btn");
        tun_track.append(&sys_btn);
        tun_track.append(&tun_btn);
        footer.append(&tun_track);
        dash_root.append(&footer);

        {
            let store = Rc::clone(&store);
            smart_btn.connect_clicked(move |_| store.set_mode(ProxyMode::Rule));
        }
        {
            let store = Rc::clone(&store);
            global_btn.connect_clicked(move |_| store.set_mode(ProxyMode::Global));
        }
        {
            let store = Rc::clone(&store);
            sys_btn.connect_clicked(move |_| store.set_tunnel_mode(TunnelMode::SystemProxy));
        }
        {
            let store = Rc::clone(&store);
            tun_btn.connect_clicked(move |_| store.set_tunnel_mode(TunnelMode::Tun));
        }

        stack.add_named(&dash_root, Some("dashboard"));

        // Keyboard shortcuts: Ctrl+1, Ctrl+2, Ctrl+R, Ctrl+,, Ctrl+Shift+D
        let key_ctl = EventControllerKey::new();
        {
            let store = Rc::clone(&store);
            key_ctl.connect_key_pressed(move |_ctl, keyval, _keycode, mods| {
                let ctrl = mods.contains(ModifierType::CONTROL_MASK);
                let shift = mods.contains(ModifierType::SHIFT_MASK);
                if ctrl && shift && (keyval == Key::D || keyval == Key::d) {
                    store.request_open_debug();
                    return gtk::glib::Propagation::Stop;
                }
                if ctrl && !shift {
                    match keyval {
                        Key::_1 => {
                            store.set_mode(ProxyMode::Rule);
                            return gtk::glib::Propagation::Stop;
                        }
                        Key::_2 => {
                            store.set_mode(ProxyMode::Global);
                            return gtk::glib::Propagation::Stop;
                        }
                        Key::r | Key::R => {
                            store.refresh_account();
                            return gtk::glib::Propagation::Stop;
                        }
                        Key::comma => {
                            store.request_open_settings(SettingsTabId::General);
                            return gtk::glib::Propagation::Stop;
                        }
                        _ => {}
                    }
                }
                gtk::glib::Propagation::Proceed
            });
        }
        window.add_controller(key_ctl);

        // Close-to-tray when silent_launch is enabled and user is signed in.
        {
            let store = Rc::clone(&store);
            let win_weak = window.downgrade();
            window.connect_close_request(move |_| {
                let (bound, quitting) = {
                    let d = store.data.borrow();
                    (d.snapshot.account.bound, d.is_quitting)
                };
                let silent = store.prefs.borrow().is_silent_launch_enabled(bound);
                if silent && bound && !quitting {
                    store.data.borrow_mut().window_visible = false;
                    if let Some(w) = win_weak.upgrade() {
                        w.set_visible(false);
                    }
                    return gtk::glib::Propagation::Stop;
                }
                store.request_quit();
                gtk::glib::Propagation::Proceed
            });
        }

        // Reactive UI updater
        let last_groups_sig = Rc::new(RefCell::new(String::new()));
        let last_activity_sig = Rc::new(RefCell::new(String::new()));
        let last_tailnet_sig = Rc::new(RefCell::new(String::new()));
        let last_locale = Rc::new(Cell::new(store.locale()));
        let is_updating = Rc::new(Cell::new(false));
        let win_for_cb = window.clone();

        {
            let store_outer = Rc::clone(&store);
            let store = Rc::clone(&store);
            store_outer.add_listener(move || {
                if is_updating.get() {
                    return;
                }
                is_updating.set(true);

                let l10n = store.l10n();
                let locale = l10n.locale;
                let locale_changed = last_locale.get() != locale;
                last_locale.set(locale);

                let (
                    bootstrapping,
                    boot_err,
                    snap,
                    busy,
                    pinging,
                    inline_err,
                    update_phase,
                    toast,
                ) = {
                    let d = store.data.borrow();
                    (
                        d.is_bootstrapping,
                        d.bootstrap_error.clone(),
                        d.snapshot.clone(),
                        d.is_busy,
                        d.is_pinging,
                        d.inline_error.clone(),
                        d.update_phase.clone(),
                        d.toast.clone(),
                    )
                };
                let dismissed_ver = store.prefs.borrow().data.dismissed_update_version.clone();

                // Header
                status_dot.remove_css_class("chaka-dot-off");
                status_dot.remove_css_class("chaka-dot-proxy");
                status_dot.remove_css_class("chaka-dot-tailnet");
                match snap.tray_state {
                    TrayState::Off => status_dot.add_css_class("chaka-dot-off"),
                    TrayState::Proxy => status_dot.add_css_class("chaka-dot-proxy"),
                    TrayState::ProxyTailnet => status_dot.add_css_class("chaka-dot-tailnet"),
                }
                account_lbl.set_text(if snap.account.bound {
                    snap.account.display_name()
                } else {
                    "Chaka"
                });
                settings_btn.set_tooltip_text(Some(l10n.text(L10nKey::Settings)));
                if let Some(t) = toast.as_deref().filter(|s| !s.is_empty()) {
                    toast_lbl.set_text(t);
                    toast_lbl.set_visible(true);
                } else {
                    toast_lbl.set_visible(false);
                }

                // Stack page
                if bootstrapping {
                    loading_lbl.set_text(l10n.text(L10nKey::StartingChaka));
                    stack.set_visible_child_name("loading");
                } else if let Some(err) = boot_err {
                    err_title.set_text(l10n.text(L10nKey::CouldNotReachService));
                    err_detail.set_text(&err);
                    retry_btn.set_label(l10n.text(L10nKey::Retry));
                    stack.set_visible_child_name("error");
                } else if !snap.account.bound {
                    signin_sub.set_text(l10n.text(L10nKey::SignInSubtitle));
                    field_lbl.set_text(l10n.text(L10nKey::SignInFieldLabel));
                    signin_entry.set_placeholder_text(Some(l10n.text(L10nKey::SignInPlaceholder)));
                    paste_btn.set_label(l10n.text(L10nKey::Paste));
                    clear_btn.set_label(l10n.text(L10nKey::ClearInput));
                    continue_btn.set_label(l10n.text(L10nKey::ContinueAction));
                    continue_btn.set_sensitive(!busy);
                    invite_hint.set_text(l10n.text(L10nKey::SignInInviteHint));
                    if let Some(e) = &inline_err {
                        signin_err.set_text(e);
                        signin_err.set_visible(true);
                    } else {
                        signin_err.set_visible(false);
                    }
                    stack.set_visible_child_name("signin");
                } else {
                    stack.set_visible_child_name("dashboard");

                    // Hero Deck
                    *hero_emblem_state.borrow_mut() = snap.tray_state;
                    hero_dial.queue_draw();

                    hero_status.set_text(if snap.connected {
                        l10n.text(L10nKey::Connected)
                    } else {
                        l10n.text(L10nKey::Disconnected)
                    });
                    if let Some(tn) = snap.active_tailnet() {
                        hero_tailnet_badge.set_text(&format!("· {}", tn.name));
                        hero_tailnet_badge.set_visible(true);
                    } else {
                        hero_tailnet_badge.set_visible(false);
                    }

                    let mode_word = match snap.mode {
                        ProxyMode::Rule => l10n.text(L10nKey::Smart),
                        ProxyMode::Global => l10n.text(L10nKey::Global),
                    };
                    let tun_word = match snap.tunnel_mode {
                        TunnelMode::SystemProxy => l10n.text(L10nKey::SystemProxy),
                        TunnelMode::Tun => l10n.text(L10nKey::Tun),
                    };
                    let selected_title = snap
                        .selected_node_item()
                        .map(|n| n.display_title().to_string())
                        .unwrap_or_else(|| snap.selected_node.clone());
                    hero_sub.set_text(&if selected_title.is_empty() {
                        format!("{mode_word} · {tun_word}")
                    } else {
                        format!("{selected_title} · {mode_word}")
                    });

                    clear_latency_classes(&hero_latency);
                    if let Some(ms) = snap.selected_node_item().and_then(|n| n.delay_ms) {
                        if ms >= 0 {
                            hero_latency.set_text(&format!("{ms} ms"));
                            hero_latency.add_css_class(latency::css_class(ms));
                            hero_latency.set_visible(true);
                        } else {
                            hero_latency.set_text(l10n.text(L10nKey::Timeout));
                            hero_latency.add_css_class("latency-danger");
                            hero_latency.set_visible(true);
                        }
                    } else {
                        hero_latency.set_visible(false);
                    }

                    connect_btn.set_sensitive(!busy);
                    connect_btn.remove_css_class("chaka-btn-primary");
                    connect_btn.remove_css_class("chaka-btn-secondary");
                    if snap.connected {
                        connect_btn.set_label(l10n.text(L10nKey::Disconnect));
                        connect_btn.add_css_class("chaka-btn-secondary");
                    } else {
                        connect_btn.set_label(l10n.text(L10nKey::Connect));
                        connect_btn.add_css_class("chaka-btn-primary");
                    }

                    // Priority Banner
                    rebuild_priority_banner(
                        &banner_slot,
                        &store,
                        &snap,
                        inline_err.as_deref(),
                        &update_phase,
                        dismissed_ver.as_deref(),
                    );

                    // Quota Card
                    let q = &snap.account.quota;
                    quota_val.set_text(&format!("{} / {}", q.used_label(), if q.is_unlimited() {
                        l10n.text(L10nKey::Unlimited).to_string()
                    } else {
                        q.total_label()
                    }));
                    quota_pct.set_text(&q.percent_label());
                    quota_bar.set_fraction(q.fraction());
                    quota_bar.remove_css_class("chaka-quota-warn");
                    quota_bar.remove_css_class("chaka-quota-error");
                    if q.is_over_quota() {
                        quota_bar.add_css_class("chaka-quota-error");
                    } else if q.fraction() >= 0.85 {
                        quota_bar.add_css_class("chaka-quota-warn");
                    }
                    refresh_btn.set_tooltip_text(Some(l10n.text(L10nKey::RefreshUsage)));
                    refresh_btn.set_sensitive(!busy);

                    let pts = snap.account.daily_traffic.as_deref().unwrap_or(&[]);
                    let act_sig = serde_json::to_string(&(pts, &snap.account.expires_at)).unwrap_or_default();
                    if locale_changed || *last_activity_sig.borrow() != act_sig {
                        *last_activity_sig.borrow_mut() = act_sig;
                        clear_children(&activity_slot);
                        activity_slot.append(&build_daily_activity_strip(
                            pts,
                            snap.account.expires_at.as_deref(),
                            locale,
                        ));
                    }

                    // Tailnet strip
                    let tn_sig = serde_json::to_string(&(&snap.tailnets, &snap.active_tailnet_id)).unwrap_or_default();
                    if locale_changed || *last_tailnet_sig.borrow() != tn_sig {
                        *last_tailnet_sig.borrow_mut() = tn_sig;
                        rebuild_tailnet_strip(&tailnet_slot, &store, &win_for_cb, &snap);
                    }

                    // Lines list
                    lines_lbl.set_text(l10n.text(L10nKey::Lines));
                    ping_btn.set_label(l10n.text(L10nKey::Ping));
                    ping_btn.set_tooltip_text(Some(l10n.text(L10nKey::PingHelp)));
                    ping_btn.set_sensitive(!pinging);
                    let grp_sig = serde_json::to_string(&(&snap.groups, &snap.selected_node)).unwrap_or_default();
                    if locale_changed || *last_groups_sig.borrow() != grp_sig {
                        *last_groups_sig.borrow_mut() = grp_sig;
                        rebuild_lines_list(&lines_list, &store, &snap);
                    }

                    // Footer controls
                    smart_btn.set_label(l10n.text(L10nKey::Smart));
                    smart_btn.set_tooltip_text(Some(l10n.text(L10nKey::SmartModeHelp)));
                    global_btn.set_label(l10n.text(L10nKey::Global));
                    global_btn.set_tooltip_text(Some(l10n.text(L10nKey::GlobalModeHelp)));
                    sys_btn.set_label(l10n.text(L10nKey::SystemProxy));
                    sys_btn.set_tooltip_text(Some(l10n.text(L10nKey::TunSwitchToSystemHelp)));
                    tun_btn.set_label(l10n.text(L10nKey::Tun));
                    tun_btn.set_tooltip_text(Some(if snap.tun_privileged {
                        l10n.text(L10nKey::TunSwitchToTunHelp)
                    } else {
                        l10n.text(L10nKey::TunEnableAdminHelp)
                    }));

                    toggle_class(&smart_btn, "chaka-seg-active", snap.mode == ProxyMode::Rule);
                    toggle_class(&global_btn, "chaka-seg-active", snap.mode == ProxyMode::Global);
                    toggle_class(
                        &sys_btn,
                        "chaka-seg-active",
                        snap.tunnel_mode == TunnelMode::SystemProxy,
                    );
                    toggle_class(
                        &tun_btn,
                        "chaka-seg-active-tun",
                        snap.tunnel_mode == TunnelMode::Tun,
                    );
                }

                is_updating.set(false);
            });
        }

        Self { window }
    }
}

fn rebuild_priority_banner(
    slot: &GtkBox,
    store: &Rc<AppStore>,
    snap: &StateSnapshot,
    inline_err: Option<&str>,
    phase: &updater::AppUpdatePhase,
    dismissed_ver: Option<&str>,
) {
    clear_children(slot);
    let l10n = store.l10n();

    // 1. Inline error
    if let Some(err) = inline_err.filter(|s| !s.is_empty()) {
        let row = make_banner_row("chaka-banner-error", err);
        let close = Button::with_label("×");
        close.add_css_class("chaka-btn-ghost");
        close.set_tooltip_text(Some(l10n.text(L10nKey::DismissError)));
        let st = Rc::clone(store);
        close.connect_clicked(move |_| st.clear_error());
        row.append(&close);
        slot.append(&row);
        slot.set_visible(true);
        return;
    }

    // 2. Update required
    if let Some(up) = snap.update.as_ref().filter(|u| u.status == UpdateStatus::UpdateRequired) {
        let ver = up.display_latest_version();
        let row = make_banner_row(
            "chaka-banner-error",
            &l10n.format(L10nKey::UpdateRequiredTitle, &[&ver]),
        );
        row.append(&make_update_action_button(store, up, phase));
        slot.append(&row);
        slot.set_visible(true);
        return;
    }

    // 3. Staged update ready to restart
    if phase.stage == AppUpdateStage::ReadyToRestart {
        let ver = phase.version.as_deref().unwrap_or("");
        let row = make_banner_row(
            "chaka-banner-accent",
            &l10n.format(L10nKey::UpdateReadyToRestart, &[ver]),
        );
        let btn = Button::with_label(l10n.text(L10nKey::RestartToUpdate));
        btn.add_css_class("chaka-btn-primary");
        let st = Rc::clone(store);
        btn.connect_clicked(move |_| st.apply_staged_update());
        row.append(&btn);
        slot.append(&row);
        slot.set_visible(true);
        return;
    }

    // 4. Privileged helper upgrade needed
    if let Some(helper) = snap.helper.as_ref().filter(|h| h.installed && h.needs_upgrade()) {
        let msg_key = match helper.status {
            crate::protocol::HelperStatus::Legacy => L10nKey::HelperLegacyBanner,
            crate::protocol::HelperStatus::Incompatible => L10nKey::HelperIncompatibleBanner,
            _ => L10nKey::HelperOutdatedBanner,
        };
        let row = make_banner_row("chaka-banner-warn", l10n.text(msg_key));
        let btn = Button::with_label(l10n.text(L10nKey::UpdateService));
        btn.add_css_class("chaka-btn-secondary");
        let st = Rc::clone(store);
        btn.connect_clicked(move |_| st.install_or_upgrade_helper(false));
        row.append(&btn);
        slot.append(&row);
        slot.set_visible(true);
        return;
    }

    // 5. Optional update available (not dismissed)
    if let Some(up) = snap.update.as_ref().filter(|u| {
        u.status == UpdateStatus::UpdateAvailable
            && u.latest_version.as_deref() != dismissed_ver
    }) {
        let ver = up.display_latest_version();
        let row = make_banner_row(
            "chaka-banner-accent",
            &l10n.format(L10nKey::UpdateAvailableTitle, &[&ver]),
        );
        row.append(&make_update_action_button(store, up, phase));
        let dismiss = Button::with_label("×");
        dismiss.add_css_class("chaka-btn-ghost");
        let st = Rc::clone(store);
        let raw_ver = up.latest_version.clone().unwrap_or_default();
        dismiss.connect_clicked(move |_| st.dismiss_update(raw_ver.clone()));
        row.append(&dismiss);
        slot.append(&row);
        slot.set_visible(true);
        return;
    }

    slot.set_visible(false);
}

fn make_banner_row(css_class: &str, text: &str) -> GtkBox {
    let row = GtkBox::new(Orientation::Horizontal, 8);
    row.add_css_class("chaka-banner");
    row.add_css_class(css_class);
    let lbl = Label::new(Some(text));
    lbl.set_wrap(true);
    lbl.set_halign(Align::Start);
    lbl.set_hexpand(true);
    row.append(&lbl);
    row
}

fn make_update_action_button(
    store: &Rc<AppStore>,
    up: &UpdateInfo,
    phase: &updater::AppUpdatePhase,
) -> Button {
    let l10n = store.l10n();
    if phase.stage == AppUpdateStage::ReadyToRestart {
        let btn = Button::with_label(l10n.text(L10nKey::RestartToUpdate));
        btn.add_css_class("chaka-btn-primary");
        let st = Rc::clone(store);
        btn.connect_clicked(move |_| st.apply_staged_update());
        btn
    } else if updater::can_interactive_install(up) {
        let btn = Button::with_label(l10n.text(L10nKey::UpdateNow));
        btn.add_css_class("chaka-btn-primary");
        btn.set_sensitive(!phase.is_transferring());
        let st = Rc::clone(store);
        let info = up.clone();
        btn.connect_clicked(move |_| st.start_update_download(info.clone(), false));
        btn
    } else {
        let btn = Button::with_label(l10n.text(L10nKey::DownloadUpdate));
        btn.add_css_class("chaka-btn-secondary");
        let url = up.action_url().map(str::to_string);
        btn.connect_clicked(move |_| {
            if let Some(u) = url.as_deref() {
                platform::open_external_https(u);
            }
        });
        btn
    }
}

fn rebuild_tailnet_strip(
    slot: &GtkBox,
    store: &Rc<AppStore>,
    parent_win: &adw::ApplicationWindow,
    snap: &StateSnapshot,
) {
    clear_children(slot);
    let l10n = store.l10n();

    if snap.tailnets.is_empty() {
        let bar = GtkBox::new(Orientation::Horizontal, 8);
        bar.add_css_class("chaka-card-subtle");
        bar.set_margin_top(0);
        let inner = GtkBox::new(Orientation::Horizontal, 8);
        inner.set_margin_start(10);
        inner.set_margin_end(8);
        inner.set_margin_top(5);
        inner.set_margin_bottom(5);
        inner.set_hexpand(true);
        let title = Label::new(Some(l10n.text(L10nKey::Tailnet)));
        title.add_css_class("chaka-meta");
        let none = Label::new(Some(l10n.text(L10nKey::TailnetNoneConnected)));
        none.add_css_class("chaka-caption");
        none.set_hexpand(true);
        none.set_halign(Align::Start);
        let add_btn = Button::with_label(&format!("+ {}", l10n.text(L10nKey::Add)));
        add_btn.add_css_class("chaka-chip");
        add_btn.set_tooltip_text(Some(l10n.text(L10nKey::AddTailnetProfileHelp)));
        let st = Rc::clone(store);
        add_btn.connect_clicked(move |_| st.request_open_tailnet());
        inner.append(&title);
        inner.append(&none);
        inner.append(&add_btn);
        bar.append(&inner);
        slot.append(&bar);
        return;
    }

    let scroller = ScrolledWindow::builder()
        .hscrollbar_policy(PolicyType::Automatic)
        .vscrollbar_policy(PolicyType::Never)
        .build();
    let row = GtkBox::new(Orientation::Horizontal, 6);
    row.set_margin_top(1);
    row.set_margin_bottom(1);

    let title = Label::new(Some(l10n.text(L10nKey::Tailnet)));
    title.add_css_class("chaka-caption");
    title.set_valign(Align::Center);
    row.append(&title);

    let off_btn = Button::with_label(l10n.text(L10nKey::Off));
    off_btn.add_css_class("chaka-chip");
    if snap.active_tailnet_id.as_deref().unwrap_or("").is_empty() {
        off_btn.add_css_class("chaka-chip-active");
    }
    {
        let st = Rc::clone(store);
        off_btn.connect_clicked(move |_| st.disconnect_tailnet());
    }
    row.append(&off_btn);

    for profile in &snap.tailnets {
        let needs_auth = profile.auth_url.as_deref().map(|s| !s.is_empty()).unwrap_or(false);
        let prefix = if profile.driver == TailnetDriver::System {
            "💻 "
        } else if needs_auth {
            "⚠ "
        } else {
            ""
        };
        let chip = Button::with_label(&format!("{prefix}{}", profile.name));
        chip.add_css_class("chaka-chip");
        if profile.active || snap.active_tailnet_id.as_deref() == Some(profile.id.as_str()) {
            chip.add_css_class("chaka-chip-active");
        } else if needs_auth {
            chip.add_css_class("chaka-chip-warn");
            chip.set_tooltip_text(Some(l10n.text(L10nKey::TailnetNeedsAuthHelp)));
        }

        {
            let st = Rc::clone(store);
            let prof = profile.clone();
            chip.connect_clicked(move |_| {
                if let Some(url) = prof.auth_url.as_deref().filter(|s| !s.is_empty()) {
                    platform::open_external_https(url);
                } else {
                    st.switch_tailnet(prof.id.clone());
                }
            });
        }

        // Right-click context popover
        let right_click = GestureClick::builder().button(3).build();
        {
            let chip_ref = chip.clone();
            let st = Rc::clone(store);
            let prof = profile.clone();
            let win_ref = parent_win.clone();
            right_click.connect_pressed(move |_g, _n, _x, _y| {
                let pop = make_tailnet_popover(&chip_ref, &st, &win_ref, &prof);
                pop.popup();
            });
        }
        chip.add_controller(right_click);
        row.append(&chip);
    }

    let add_btn = Button::with_label("+");
    add_btn.add_css_class("chaka-chip");
    add_btn.set_tooltip_text(Some(l10n.text(L10nKey::AddTailnetProfileHelp)));
    {
        let st = Rc::clone(store);
        add_btn.connect_clicked(move |_| st.request_open_tailnet());
    }
    row.append(&add_btn);

    scroller.set_child(Some(&row));
    slot.append(&scroller);
}

fn make_tailnet_popover(
    anchor: &Button,
    store: &Rc<AppStore>,
    parent_win: &adw::ApplicationWindow,
    profile: &TailnetProfile,
) -> Popover {
    let l10n = store.l10n();
    let pop = Popover::new();
    pop.add_css_class("chaka-popover");
    pop.set_parent(anchor);
    let menu = GtkBox::new(Orientation::Vertical, 4);

    if let Some(url) = profile.auth_url.as_deref().filter(|s| !s.is_empty()) {
        let auth_btn = Button::with_label(l10n.text(L10nKey::AuthorizeInBrowser));
        auth_btn.add_css_class("chaka-btn-ghost");
        let u = url.to_string();
        let pop_c = pop.clone();
        auth_btn.connect_clicked(move |_| {
            platform::open_external_https(&u);
            pop_c.popdown();
        });
        menu.append(&auth_btn);
    }

    if let Some(ip) = profile.ips.as_ref().and_then(|v| v.first()) {
        let copy_btn = Button::with_label(&l10n.format(L10nKey::CopyIpFormat, &[ip]));
        copy_btn.add_css_class("chaka-btn-ghost");
        let ip_s = ip.clone();
        let st = Rc::clone(store);
        let copied_msg = l10n.text(L10nKey::Copied).to_string();
        let pop_c = pop.clone();
        copy_btn.connect_clicked(move |_| {
            copy_to_clipboard(&ip_s);
            st.show_toast(copied_msg.clone());
            pop_c.popdown();
        });
        menu.append(&copy_btn);
    }

    let remove_btn = Button::with_label(l10n.text(L10nKey::RemoveEllipsis));
    remove_btn.add_css_class("chaka-btn-danger");
    {
        let st = Rc::clone(store);
        let prof_id = profile.id.clone();
        let prof_name = profile.name.clone();
        let win_ref = parent_win.clone();
        let pop_c = pop.clone();
        remove_btn.connect_clicked(move |_| {
            pop_c.popdown();
            let l = st.l10n();
            let dlg = adw::AlertDialog::builder()
                .heading(l.format(L10nKey::RemoveTailnetConfirmTitle, &[&prof_name]))
                .body(l.text(L10nKey::RemoveTailnetConfirmBody))
                .build();
            dlg.add_response("cancel", l.text(L10nKey::Cancel));
            dlg.add_response("remove", l.text(L10nKey::Remove));
            dlg.set_response_appearance("remove", adw::ResponseAppearance::Destructive);
            let st2 = Rc::clone(&st);
            let id2 = prof_id.clone();
            dlg.connect_response(None, move |_, resp| {
                if resp == "remove" {
                    st2.remove_tailnet(id2.clone());
                }
            });
            dlg.present(Some(&win_ref));
        });
    }
    menu.append(&remove_btn);
    pop.set_child(Some(&menu));
    pop
}

fn rebuild_lines_list(list: &GtkBox, store: &Rc<AppStore>, snap: &StateSnapshot) {
    clear_children(list);
    let l10n = store.l10n();

    if snap.groups.is_empty() {
        let empty = GtkBox::new(Orientation::Vertical, 4);
        empty.add_css_class("chaka-card-subtle");
        let t = Label::new(Some(l10n.text(L10nKey::NoLinesAvailable)));
        t.add_css_class("chaka-body");
        t.set_margin_top(18);
        let s = Label::new(Some(l10n.text(L10nKey::RefreshToSyncLines)));
        s.add_css_class("chaka-caption");
        s.set_margin_bottom(18);
        empty.append(&t);
        empty.append(&s);
        list.append(&empty);
        return;
    }

    for group in &snap.groups {
        list.append(&build_group_card(store, group, &snap.selected_node));
    }
}

fn build_group_card(store: &Rc<AppStore>, group: &NodeGroup, selected_name: &str) -> GtkBox {
    let l10n = store.l10n();
    let card = GtkBox::new(Orientation::Vertical, 0);
    card.add_css_class("chaka-card");

    let header_text = l10n.group_label(&group.id, &group.label);
    let header_lbl = Label::new(Some(header_text));
    header_lbl.add_css_class("chaka-group-header");
    header_lbl.set_halign(Align::Start);
    card.append(&header_lbl);

    let header_lower = header_text.to_lowercase();
    let raw_lower = group.label.to_lowercase();

    for node in &group.nodes {
        let is_selected = node.name == selected_name;
        let row = GtkBox::new(Orientation::Horizontal, 8);
        row.add_css_class("chaka-node-row");
        if is_selected {
            row.add_css_class("chaka-node-selected");
        }

        let sel_bar = GtkBox::new(Orientation::Vertical, 0);
        sel_bar.add_css_class("chaka-sel-bar");
        if is_selected {
            sel_bar.add_css_class("chaka-sel-bar-active");
        }
        row.append(&sel_bar);

        let flag_str = node.flag_emoji();
        let flag_lbl = Label::new(Some(if flag_str.is_empty() { "🌐" } else { &flag_str }));
        flag_lbl.set_width_request(20);
        row.append(&flag_lbl);

        let title_lbl = Label::new(Some(node.display_title()));
        title_lbl.add_css_class("chaka-body");
        title_lbl.set_halign(Align::Start);
        title_lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
        title_lbl.set_hexpand(true);
        row.append(&title_lbl);

        if let Some(raw_tag) = node.compact_tag() {
            let loc_tag = l10n.compact_tag(Some(raw_tag)).unwrap_or(raw_tag);
            let redundant = header_lower.contains(&loc_tag.to_lowercase())
                || raw_lower.contains(&raw_tag.to_lowercase());
            if !redundant {
                let tag_lbl = Label::new(Some(loc_tag));
                tag_lbl.add_css_class("chaka-tag");
                tag_lbl.set_valign(Align::Center);
                row.append(&tag_lbl);
            }
        }

        if node.is_encrypted() {
            let lock_lbl = Label::new(Some("🔒"));
            lock_lbl.set_tooltip_text(Some(l10n.text(L10nKey::EnhancedEncryption)));
            row.append(&lock_lbl);
        }

        let lat_lbl = Label::new(None);
        lat_lbl.add_css_class("chaka-caption");
        lat_lbl.add_css_class("chaka-tabular");
        lat_lbl.set_width_request(54);
        lat_lbl.set_xalign(1.0);
        if let Some(ms) = node.delay_ms {
            if ms >= 0 {
                lat_lbl.set_text(&format!("{ms} ms"));
                lat_lbl.add_css_class(latency::css_class(ms));
            } else {
                lat_lbl.set_text(l10n.text(L10nKey::Timeout));
                lat_lbl.add_css_class("latency-danger");
            }
        } else {
            lat_lbl.set_text("—");
        }
        row.append(&lat_lbl);

        let check_lbl = Label::new(Some(if is_selected { "✓" } else { "" }));
        check_lbl.add_css_class("chaka-accent");
        check_lbl.set_width_request(14);
        row.append(&check_lbl);

        // Left-click selects line
        let click = GestureClick::builder().button(1).build();
        {
            let st = Rc::clone(store);
            let node_name = node.name.clone();
            click.connect_released(move |_, _, _, _| {
                st.select_node(node_name.clone());
            });
        }
        row.add_controller(click);

        // Right-click opens Copy Line Name / Ping popover
        let rclick = GestureClick::builder().button(3).build();
        {
            let st = Rc::clone(store);
            let node_name = node.name.clone();
            let row_ref = row.clone();
            rclick.connect_pressed(move |_, _, _, _| {
                let l = st.l10n();
                let pop = Popover::new();
                pop.add_css_class("chaka-popover");
                pop.set_parent(&row_ref);
                let box_m = GtkBox::new(Orientation::Vertical, 4);

                let copy_btn = Button::with_label(l.text(L10nKey::CopyLineName));
                copy_btn.add_css_class("chaka-btn-ghost");
                let nm = node_name.clone();
                let st2 = Rc::clone(&st);
                let copied = l.text(L10nKey::Copied).to_string();
                let pop_c = pop.clone();
                copy_btn.connect_clicked(move |_| {
                    copy_to_clipboard(&nm);
                    st2.show_toast(copied.clone());
                    pop_c.popdown();
                });

                let ping_one = Button::with_label(l.text(L10nKey::Ping));
                ping_one.add_css_class("chaka-btn-ghost");
                let nm2 = node_name.clone();
                let st3 = Rc::clone(&st);
                let pop_c2 = pop.clone();
                ping_one.connect_clicked(move |_| {
                    st3.test_delays(Some(vec![nm2.clone()]));
                    pop_c2.popdown();
                });

                box_m.append(&copy_btn);
                box_m.append(&ping_one);
                pop.set_child(Some(&box_m));
                pop.popup();
            });
        }
        row.add_controller(rclick);

        card.append(&row);
    }
    card
}

pub fn copy_to_clipboard(text: &str) {
    if let Some(display) = gtk::gdk::Display::default() {
        display.clipboard().set_text(text);
    }
}

pub fn clear_children(container: &GtkBox) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

fn toggle_class(widget: &impl IsA<gtk::Widget>, class: &str, active: bool) {
    if active {
        widget.add_css_class(class);
    } else {
        widget.remove_css_class(class);
    }
}

fn clear_latency_classes(lbl: &Label) {
    lbl.remove_css_class("latency-positive");
    lbl.remove_css_class("latency-warning");
    lbl.remove_css_class("latency-slow");
    lbl.remove_css_class("latency-danger");
}
