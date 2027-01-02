//! 480x520 4-tab Settings window with 5-click version trigger for the hidden Debug Console.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk4::gdk::{Key, ModifierType};
use gtk4::prelude::*;
use gtk4::{
    self as gtk, Align, Box as GtkBox, Button, DropDown, EventControllerKey, Expander,
    GestureClick, Label, Orientation, PolicyType, ProgressBar, ScrolledWindow, Stack, Switch,
};
use libadwaita as adw;
use libadwaita::prelude::*;

use crate::identity;
use crate::l10n::{AppLanguage, L10nKey};
use crate::platform;
use crate::protocol::{HelperStatus, SettingsTabId, UpdateStatus};
use crate::ui::main_window::{clear_children, copy_to_clipboard};
use crate::ui::state::AppStore;
use crate::updater::{self, AppUpdateStage};

pub struct SettingsWindow {
    pub window: adw::Window,
    tab_stack: Stack,
    tab_btns: [Button; 4],
}

impl SettingsWindow {
    pub fn new(parent: &adw::ApplicationWindow, store: Rc<AppStore>) -> Self {
        let window = adw::Window::builder()
            .title("Settings")
            .transient_for(parent)
            .default_width(480)
            .default_height(520)
            .width_request(420)
            .height_request(440)
            .hide_on_close(true)
            .build();
        window.add_css_class("chaka-window");

        let root = GtkBox::new(Orientation::Vertical, 0);
        window.set_content(Some(&root));

        let header = adw::HeaderBar::new();
        header.add_css_class("chaka-headerbar");
        let title_lbl = Label::new(Some("Settings"));
        title_lbl.add_css_class("chaka-sheet-title");
        header.set_title_widget(Some(&title_lbl));
        root.append(&header);

        // 4-tab segmented switcher
        let tab_bar_wrap = GtkBox::new(Orientation::Horizontal, 0);
        tab_bar_wrap.set_margin_start(14);
        tab_bar_wrap.set_margin_end(14);
        tab_bar_wrap.set_margin_bottom(8);
        let tab_track = GtkBox::new(Orientation::Horizontal, 2);
        tab_track.add_css_class("chaka-seg-track");
        tab_track.set_homogeneous(true);
        tab_track.set_hexpand(true);

        let tab_general = Button::with_label("General");
        let tab_network = Button::with_label("Network");
        let tab_updates = Button::with_label("Updates");
        let tab_account = Button::with_label("Account");
        let tab_btns = [
            tab_general.clone(),
            tab_network.clone(),
            tab_updates.clone(),
            tab_account.clone(),
        ];
        for btn in &tab_btns {
            btn.add_css_class("chaka-seg-btn");
            tab_track.append(btn);
        }
        tab_bar_wrap.append(&tab_track);
        root.append(&tab_bar_wrap);

        let tab_stack = Stack::new();
        tab_stack.set_vexpand(true);
        tab_stack.set_hexpand(true);
        root.append(&tab_stack);

        // --- General Tab ---
        let gen_box = make_tab_page();
        let app_card = GtkBox::new(Orientation::Vertical, 0);
        app_card.add_css_class("chaka-card");
        let lang_row = make_settings_row(true);
        let lang_lbl = Label::new(Some("Language"));
        lang_lbl.add_css_class("chaka-body");
        lang_lbl.set_hexpand(true);
        lang_lbl.set_halign(Align::Start);
        let lang_dropdown = DropDown::from_strings(&["Follow System", "English", "简体中文", "繁體中文"]);
        lang_row.append(&lang_lbl);
        lang_row.append(&lang_dropdown);
        app_card.append(&lang_row);
        gen_box.append(&app_card);

        let startup_card = GtkBox::new(Orientation::Vertical, 0);
        startup_card.add_css_class("chaka-card");

        let login_row = make_settings_row(true);
        let login_txt = GtkBox::new(Orientation::Vertical, 2);
        login_txt.set_hexpand(true);
        let login_title = Label::new(Some("Launch at login"));
        login_title.add_css_class("chaka-body");
        login_title.set_halign(Align::Start);
        let login_sub = Label::new(None);
        login_sub.add_css_class("chaka-caption");
        login_sub.set_halign(Align::Start);
        login_sub.set_wrap(true);
        login_txt.append(&login_title);
        login_txt.append(&login_sub);
        let login_sw = Switch::new();
        login_sw.set_valign(Align::Center);
        login_row.append(&login_txt);
        login_row.append(&login_sw);
        startup_card.append(&login_row);

        let silent_row = make_settings_row(false);
        let silent_txt = GtkBox::new(Orientation::Vertical, 2);
        silent_txt.set_hexpand(true);
        let silent_title = Label::new(Some("Start silently"));
        silent_title.add_css_class("chaka-body");
        silent_title.set_halign(Align::Start);
        let silent_sub = Label::new(None);
        silent_sub.add_css_class("chaka-caption");
        silent_sub.set_halign(Align::Start);
        silent_sub.set_wrap(true);
        silent_txt.append(&silent_title);
        silent_txt.append(&silent_sub);
        let silent_sw = Switch::new();
        silent_sw.set_valign(Align::Center);
        silent_row.append(&silent_txt);
        silent_row.append(&silent_sw);
        startup_card.append(&silent_row);
        gen_box.append(&startup_card);

        tab_stack.add_named(&wrap_scroll(gen_box), Some("general"));

        // --- Network Tab ---
        let net_box = make_tab_page();
        let helper_card = GtkBox::new(Orientation::Vertical, 6);
        helper_card.add_css_class("chaka-card");
        net_box.append(&helper_card);

        let diag_card = GtkBox::new(Orientation::Vertical, 6);
        diag_card.add_css_class("chaka-card");
        net_box.append(&diag_card);

        let tn_card = GtkBox::new(Orientation::Vertical, 6);
        tn_card.add_css_class("chaka-card");
        net_box.append(&tn_card);

        tab_stack.add_named(&wrap_scroll(net_box), Some("network"));

        // --- Updates Tab ---
        let upd_box = make_tab_page();
        let ver_card = GtkBox::new(Orientation::Vertical, 6);
        ver_card.add_css_class("chaka-card");
        let ver_inner = GtkBox::new(Orientation::Vertical, 8);
        ver_inner.set_margin_start(12);
        ver_inner.set_margin_end(12);
        ver_inner.set_margin_top(10);
        ver_inner.set_margin_bottom(10);

        let ver_row = GtkBox::new(Orientation::Horizontal, 8);
        let ver_title = Label::new(Some("App"));
        ver_title.add_css_class("chaka-body");
        ver_title.set_hexpand(true);
        ver_title.set_halign(Align::Start);

        // 5-tap version trigger within 3 seconds opens hidden Debug Console
        let ver_lbl = Label::new(Some(&format!("v{}", identity::APP_VERSION)));
        ver_lbl.add_css_class("chaka-clickable-version");
        ver_lbl.set_cursor_from_name(Some("pointer"));
        let tap_state = Rc::new(RefCell::new((0u32, Instant::now())));
        let tap_gesture = GestureClick::builder().button(1).build();
        {
            let st = Rc::clone(&store);
            let taps = Rc::clone(&tap_state);
            tap_gesture.connect_released(move |_, _, _, _| {
                let mut g = taps.borrow_mut();
                let now = Instant::now();
                if now.duration_since(g.1) > Duration::from_secs(3) {
                    g.0 = 1;
                    g.1 = now;
                } else {
                    g.0 += 1;
                }
                if g.0 >= 5 {
                    g.0 = 0;
                    st.request_open_debug();
                }
            });
        }
        ver_lbl.add_controller(tap_gesture);
        ver_row.append(&ver_title);
        ver_row.append(&ver_lbl);
        ver_inner.append(&ver_row);

        let upd_status_lbl = Label::new(None);
        upd_status_lbl.add_css_class("chaka-meta");
        upd_status_lbl.set_halign(Align::Start);
        upd_status_lbl.set_wrap(true);
        ver_inner.append(&upd_status_lbl);

        let upd_progress = ProgressBar::new();
        upd_progress.add_css_class("chaka-quota");
        upd_progress.set_visible(false);
        ver_inner.append(&upd_progress);

        let upd_actions = GtkBox::new(Orientation::Horizontal, 8);
        let check_btn = Button::with_label("Check for Updates");
        check_btn.add_css_class("chaka-btn-secondary");
        let upd_primary_slot = GtkBox::new(Orientation::Horizontal, 8);
        let notes_btn = Button::with_label("Release Notes");
        notes_btn.add_css_class("chaka-btn-ghost");
        notes_btn.set_visible(false);
        {
            let st = Rc::clone(&store);
            check_btn.connect_clicked(move |_| st.check_updates(true));
        }
        upd_actions.append(&check_btn);
        upd_actions.append(&upd_primary_slot);
        upd_actions.append(&notes_btn);
        ver_inner.append(&upd_actions);
        ver_card.append(&ver_inner);
        upd_box.append(&ver_card);

        let upd_opts = GtkBox::new(Orientation::Vertical, 0);
        upd_opts.add_css_class("chaka-card");
        let auto_check_row = make_settings_row(true);
        let auto_check_lbl = Label::new(Some("Auto-check updates"));
        auto_check_lbl.add_css_class("chaka-body");
        auto_check_lbl.set_hexpand(true);
        auto_check_lbl.set_halign(Align::Start);
        let auto_check_sw = Switch::new();
        auto_check_row.append(&auto_check_lbl);
        auto_check_row.append(&auto_check_sw);
        upd_opts.append(&auto_check_row);

        let auto_install_row = make_settings_row(false);
        let ai_txt = GtkBox::new(Orientation::Vertical, 2);
        ai_txt.set_hexpand(true);
        let auto_install_lbl = Label::new(Some("Auto-install updates"));
        auto_install_lbl.add_css_class("chaka-body");
        auto_install_lbl.set_halign(Align::Start);
        let auto_install_sub = Label::new(None);
        auto_install_sub.add_css_class("chaka-caption");
        auto_install_sub.set_halign(Align::Start);
        auto_install_sub.set_wrap(true);
        ai_txt.append(&auto_install_lbl);
        ai_txt.append(&auto_install_sub);
        let auto_install_sw = Switch::new();
        auto_install_sw.set_valign(Align::Center);
        auto_install_row.append(&ai_txt);
        auto_install_row.append(&auto_install_sw);
        upd_opts.append(&auto_install_row);
        upd_box.append(&upd_opts);

        let details_exp = Expander::new(Some("Details"));
        let details_card = GtkBox::new(Orientation::Vertical, 4);
        details_card.add_css_class("chaka-card-subtle");
        let details_lbl = Label::new(None);
        details_lbl.add_css_class("chaka-caption");
        details_lbl.add_css_class("chaka-tabular");
        details_lbl.set_halign(Align::Start);
        details_lbl.set_margin_start(12);
        details_lbl.set_margin_top(8);
        details_lbl.set_margin_bottom(8);
        details_card.append(&details_lbl);
        details_exp.set_child(Some(&details_card));
        upd_box.append(&details_exp);

        tab_stack.add_named(&wrap_scroll(upd_box), Some("updates"));

        // --- Account Tab ---
        let acc_box = make_tab_page();
        let acc_card = GtkBox::new(Orientation::Vertical, 8);
        acc_card.add_css_class("chaka-card");
        acc_box.append(&acc_card);
        tab_stack.add_named(&wrap_scroll(acc_box), Some("account"));

        // Wire tab switches
        for (idx, tab_id) in [
            SettingsTabId::General,
            SettingsTabId::Network,
            SettingsTabId::Updates,
            SettingsTabId::Account,
        ]
        .into_iter()
        .enumerate()
        {
            let stack_c = tab_stack.clone();
            let btns_c = tab_btns.clone();
            tab_btns[idx].connect_clicked(move |_| {
                select_tab_ui(&stack_c, &btns_c, tab_id);
            });
        }

        // Ctrl+Shift+D opens Debug Console from Settings too
        let key_ctl = EventControllerKey::new();
        {
            let st = Rc::clone(&store);
            key_ctl.connect_key_pressed(move |_, keyval, _, mods| {
                if mods.contains(ModifierType::CONTROL_MASK)
                    && mods.contains(ModifierType::SHIFT_MASK)
                    && (keyval == Key::D || keyval == Key::d)
                {
                    st.request_open_debug();
                    return gtk::glib::Propagation::Stop;
                }
                gtk::glib::Propagation::Proceed
            });
        }
        window.add_controller(key_ctl);

        // Guarded switch / dropdown callbacks
        let syncing = Rc::new(Cell::new(false));
        {
            let st = Rc::clone(&store);
            let sync = Rc::clone(&syncing);
            lang_dropdown.connect_selected_notify(move |dd| {
                if sync.get() {
                    return;
                }
                let lang = match dd.selected() {
                    1 => AppLanguage::En,
                    2 => AppLanguage::ZhHans,
                    3 => AppLanguage::ZhHant,
                    _ => AppLanguage::System,
                };
                st.set_language(lang);
            });
        }
        {
            let st = Rc::clone(&store);
            let sync = Rc::clone(&syncing);
            login_sw.connect_active_notify(move |sw| {
                if !sync.get() {
                    st.set_launch_at_login(sw.is_active());
                }
            });
        }
        {
            let st = Rc::clone(&store);
            let sync = Rc::clone(&syncing);
            silent_sw.connect_active_notify(move |sw| {
                if !sync.get() {
                    st.set_silent_launch(sw.is_active());
                }
            });
        }
        {
            let st = Rc::clone(&store);
            let sync = Rc::clone(&syncing);
            auto_check_sw.connect_active_notify(move |sw| {
                if !sync.get() {
                    st.set_auto_check_updates(sw.is_active());
                }
            });
        }
        {
            let st = Rc::clone(&store);
            let sync = Rc::clone(&syncing);
            auto_install_sw.connect_active_notify(move |sw| {
                if !sync.get() {
                    st.set_auto_install_updates(sw.is_active());
                }
            });
        }

        let notes_url_ref: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
        {
            let url_r = Rc::clone(&notes_url_ref);
            notes_btn.connect_clicked(move |_| {
                if let Some(u) = url_r.borrow().as_deref() {
                    platform::open_external_https(u);
                }
            });
        }

        // Listener updating all 4 tabs
        let win_clone = window.clone();
        let tab_btns_c = tab_btns.clone();
        {
            let store_outer = Rc::clone(&store);
            let store = Rc::clone(&store);
            store_outer.add_listener(move || {
                syncing.set(true);
                let l10n = store.l10n();
                title_lbl.set_text(l10n.text(L10nKey::Settings));
                win_clone.set_title(Some(l10n.text(L10nKey::Settings)));
                tab_btns_c[0].set_label(l10n.text(L10nKey::SettingsTabGeneral));
                tab_btns_c[1].set_label(l10n.text(L10nKey::SettingsTabNetwork));
                tab_btns_c[2].set_label(l10n.text(L10nKey::SettingsTabUpdates));
                tab_btns_c[3].set_label(l10n.text(L10nKey::SettingsTabAccount));

                let (snap, ver, busy, diag, is_diag, checking, phase) = {
                    let d = store.data.borrow();
                    (
                        d.snapshot.clone(),
                        d.daemon_version.clone(),
                        d.is_busy,
                        d.diag_result.clone(),
                        d.is_running_diag,
                        d.is_checking_update,
                        d.update_phase.clone(),
                    )
                };

                // General tab
                lang_lbl.set_text(l10n.text(L10nKey::Language));
                let cur_lang = store.language();
                let list_model = gtk::StringList::new(&[
                    l10n.text(L10nKey::LangFollowSystem),
                    "English",
                    "简体中文",
                    "繁體中文",
                ]);
                lang_dropdown.set_model(Some(&list_model));
                lang_dropdown.set_selected(match cur_lang {
                    AppLanguage::System => 0,
                    AppLanguage::En => 1,
                    AppLanguage::ZhHans => 2,
                    AppLanguage::ZhHant => 3,
                });

                let bound = snap.account.bound;
                let (login_on, silent_on, auto_install) = {
                    let p = store.prefs.borrow();
                    (
                        p.is_launch_at_login_enabled(bound),
                        p.is_silent_launch_enabled(bound),
                        p.data.auto_install_updates,
                    )
                };
                login_title.set_text(l10n.text(L10nKey::LaunchAtLogin));
                login_sub.set_text(l10n.text(L10nKey::LaunchAtLoginSubtitle));
                login_sw.set_active(login_on);
                login_sw.set_sensitive(bound);

                silent_title.set_text(l10n.text(L10nKey::SilentLaunch));
                silent_sub.set_text(l10n.text(L10nKey::SilentLaunchSubtitle));
                silent_sw.set_active(silent_on);
                silent_sw.set_sensitive(bound);

                // Network tab
                rebuild_helper_card(&helper_card, &store, &win_clone, &snap, busy);
                rebuild_diag_card(&diag_card, &store, diag.as_ref(), is_diag);
                rebuild_tailnets_card(&tn_card, &store, &win_clone, &snap);

                // Updates tab
                ver_title.set_text(l10n.text(L10nKey::AppVersionLabel));
                ver_lbl.set_text(&format!("v{}", identity::APP_VERSION));
                check_btn.set_label(if checking {
                    l10n.text(L10nKey::Checking)
                } else {
                    l10n.text(L10nKey::CheckForUpdates)
                });
                check_btn.set_sensitive(!checking && !phase.is_transferring());

                clear_children(&upd_primary_slot);
                let mut status_text = l10n.text(L10nKey::UpdateNotConfigured).to_string();
                let mut notes_url = None;
                if let Some(up) = snap.update.as_ref() {
                    auto_check_sw.set_active(up.auto_check);
                    notes_url = up.notes_url.clone().filter(|s| !s.is_empty());
                    status_text = match up.status {
                        UpdateStatus::UpToDate => l10n.text(L10nKey::UpToDate).to_string(),
                        UpdateStatus::UpdateAvailable => {
                            l10n.format(L10nKey::UpdateAvailableBadge, &[&up.display_latest_version()])
                        }
                        UpdateStatus::UpdateRequired => {
                            l10n.format(L10nKey::UpdateRequiredBadge, &[&up.display_latest_version()])
                        }
                        UpdateStatus::Error => up.error.clone().unwrap_or_else(|| "Error".into()),
                        UpdateStatus::Unconfigured => l10n.text(L10nKey::UpdateNotConfigured).to_string(),
                    };

                    if phase.stage == AppUpdateStage::ReadyToRestart {
                        status_text = l10n.format(
                            L10nKey::UpdateReadyToRestart,
                            &[phase.version.as_deref().unwrap_or("")],
                        );
                        let b = Button::with_label(l10n.text(L10nKey::RestartToUpdate));
                        b.add_css_class("chaka-btn-primary");
                        let st = Rc::clone(&store);
                        b.connect_clicked(move |_| st.apply_staged_update());
                        upd_primary_slot.append(&b);
                    } else if matches!(
                        up.status,
                        UpdateStatus::UpdateAvailable | UpdateStatus::UpdateRequired
                    ) {
                        if updater::can_interactive_install(up) {
                            let b = Button::with_label(l10n.text(L10nKey::UpdateNow));
                            b.add_css_class("chaka-btn-primary");
                            b.set_sensitive(!phase.is_transferring());
                            let st = Rc::clone(&store);
                            let info = up.clone();
                            b.connect_clicked(move |_| st.start_update_download(info.clone(), false));
                            upd_primary_slot.append(&b);
                        } else if let Some(u) = up.action_url().map(str::to_string) {
                            let b = Button::with_label(l10n.text(L10nKey::DownloadUpdate));
                            b.add_css_class("chaka-btn-secondary");
                            b.connect_clicked(move |_| {
                                platform::open_external_https(&u);
                            });
                            upd_primary_slot.append(&b);
                        }
                    }
                }
                match phase.stage {
                    AppUpdateStage::Downloading => {
                        upd_progress.set_visible(true);
                        upd_progress.set_fraction(phase.progress);
                        status_text = format!(
                            "{} {}%",
                            l10n.text(L10nKey::DownloadingUpdate),
                            (phase.progress * 100.0).round() as i64
                        );
                    }
                    AppUpdateStage::Verifying => {
                        upd_progress.set_visible(true);
                        upd_progress.pulse();
                        status_text = l10n.text(L10nKey::VerifyingUpdate).to_string();
                    }
                    AppUpdateStage::Installing => {
                        upd_progress.set_visible(true);
                        upd_progress.pulse();
                        status_text = l10n.text(L10nKey::InstallingUpdate).to_string();
                    }
                    AppUpdateStage::Failed => {
                        upd_progress.set_visible(false);
                        if let Some(e) = &phase.error {
                            status_text = e.clone();
                        }
                    }
                    _ => upd_progress.set_visible(false),
                }
                upd_status_lbl.set_text(&status_text);
                notes_btn.set_label(l10n.text(L10nKey::ReleaseNotes));
                notes_btn.set_visible(notes_url.is_some());
                *notes_url_ref.borrow_mut() = notes_url;

                auto_check_lbl.set_text(l10n.text(L10nKey::AutoCheckUpdates));
                auto_install_lbl.set_text(l10n.text(L10nKey::AutoInstallUpdates));
                auto_install_sub.set_text(l10n.text(L10nKey::AutoInstallUpdatesSubtitle));
                auto_install_sw.set_active(auto_install);

                details_exp.set_label(Some(l10n.text(L10nKey::Details)));
                if let Some(v) = ver {
                    details_lbl.set_text(&format!(
                        "{}: {}   {}: {}   {}: {}",
                        l10n.text(L10nKey::Core),
                        v.core_version,
                        l10n.text(L10nKey::Mode),
                        v.kernel_mode,
                        l10n.text(L10nKey::ProtocolLabel),
                        v.protocol_version
                    ));
                } else {
                    details_lbl.set_text("—");
                }

                // Account tab
                rebuild_account_card(&acc_card, &store, &win_clone, &snap);

                syncing.set(false);
            });
        }

        Self {
            window,
            tab_stack,
            tab_btns,
        }
    }

    pub fn show_tab(&self, tab: SettingsTabId) {
        select_tab_ui(&self.tab_stack, &self.tab_btns, tab);
        self.window.present();
    }
}

fn select_tab_ui(stack: &Stack, btns: &[Button; 4], tab: SettingsTabId) {
    let idx = match tab {
        SettingsTabId::General => {
            stack.set_visible_child_name("general");
            0
        }
        SettingsTabId::Network => {
            stack.set_visible_child_name("network");
            1
        }
        SettingsTabId::Updates => {
            stack.set_visible_child_name("updates");
            2
        }
        SettingsTabId::Account => {
            stack.set_visible_child_name("account");
            3
        }
    };
    for (i, b) in btns.iter().enumerate() {
        if i == idx {
            b.add_css_class("chaka-seg-active");
        } else {
            b.remove_css_class("chaka-seg-active");
        }
    }
}

fn rebuild_helper_card(
    card: &GtkBox,
    store: &Rc<AppStore>,
    parent_win: &adw::Window,
    snap: &crate::protocol::StateSnapshot,
    busy: bool,
) {
    clear_children(card);
    let l10n = store.l10n();
    let inner = GtkBox::new(Orientation::Vertical, 6);
    inner.set_margin_start(12);
    inner.set_margin_end(12);
    inner.set_margin_top(10);
    inner.set_margin_bottom(10);

    let head = GtkBox::new(Orientation::Horizontal, 8);
    let title = Label::new(Some(l10n.text(L10nKey::AllAppRouting)));
    title.add_css_class("chaka-body");
    title.set_hexpand(true);
    title.set_halign(Align::Start);

    let status_str = match snap.helper.as_ref().map(|h| h.status) {
        Some(HelperStatus::Ready) => l10n.text(L10nKey::Active),
        Some(HelperStatus::Outdated) => l10n.text(L10nKey::HelperUpdateAvailable),
        Some(HelperStatus::Incompatible | HelperStatus::Legacy) => {
            l10n.text(L10nKey::HelperUpgradeNeeded)
        }
        _ if snap.tun_privileged => l10n.text(L10nKey::Active),
        _ => l10n.text(L10nKey::NeedsAdminApproval),
    };
    let badge = Label::new(Some(status_str));
    badge.add_css_class("chaka-caption");
    head.append(&title);
    head.append(&badge);
    inner.append(&head);

    if let Some(h) = snap.helper.as_ref().filter(|h| h.installed) {
        if let Some(mv) = h.mihomo_version.as_deref().filter(|s| !s.is_empty()) {
            let sub = Label::new(Some(&l10n.format(L10nKey::HelperCoreLabel, &[mv])));
            sub.add_css_class("chaka-caption");
            sub.set_halign(Align::Start);
            inner.append(&sub);
        }
    }

    let btns = GtkBox::new(Orientation::Horizontal, 8);
    let installed = snap.helper.as_ref().map(|h| h.installed).unwrap_or(false);
    let needs_upgrade = snap.helper.as_ref().map(|h| h.needs_upgrade()).unwrap_or(false);

    if !installed {
        let en_btn = Button::with_label(l10n.text(L10nKey::Enable));
        en_btn.add_css_class("chaka-btn-primary");
        en_btn.set_sensitive(!busy);
        let st = Rc::clone(store);
        en_btn.connect_clicked(move |_| st.install_or_upgrade_helper(false));
        btns.append(&en_btn);
    } else {
        if needs_upgrade {
            let up_btn = Button::with_label(l10n.text(L10nKey::UpdateService));
            up_btn.add_css_class("chaka-btn-primary");
            up_btn.set_sensitive(!busy);
            let st = Rc::clone(store);
            up_btn.connect_clicked(move |_| st.install_or_upgrade_helper(false));
            btns.append(&up_btn);
        }
        let rm_btn = Button::with_label(l10n.text(L10nKey::RemoveEllipsis));
        rm_btn.add_css_class("chaka-btn-danger");
        rm_btn.set_sensitive(!busy);
        let st = Rc::clone(store);
        let win_c = parent_win.clone();
        rm_btn.connect_clicked(move |_| {
            let l = st.l10n();
            let dlg = adw::AlertDialog::builder()
                .heading(l.text(L10nKey::RemoveTunConfirmTitle))
                .body(l.text(L10nKey::RemoveTunConfirmBody))
                .build();
            dlg.add_response("cancel", l.text(L10nKey::Cancel));
            dlg.add_response("remove", l.text(L10nKey::Remove));
            dlg.set_response_appearance("remove", adw::ResponseAppearance::Destructive);
            let st2 = Rc::clone(&st);
            dlg.connect_response(None, move |_, resp| {
                if resp == "remove" {
                    st2.uninstall_helper();
                }
            });
            dlg.present(Some(&win_c));
        });
        btns.append(&rm_btn);
    }
    inner.append(&btns);
    card.append(&inner);
}

fn rebuild_diag_card(
    card: &GtkBox,
    store: &Rc<AppStore>,
    diag: Option<&crate::protocol::DiagResult>,
    running: bool,
) {
    clear_children(card);
    let l10n = store.l10n();
    let inner = GtkBox::new(Orientation::Vertical, 6);
    inner.set_margin_start(12);
    inner.set_margin_end(12);
    inner.set_margin_top(10);
    inner.set_margin_bottom(10);

    let head = GtkBox::new(Orientation::Horizontal, 8);
    let title = Label::new(Some(l10n.text(L10nKey::ConnectionCheck)));
    title.add_css_class("chaka-body");
    title.set_hexpand(true);
    title.set_halign(Align::Start);
    let btn = Button::with_label(if running {
        l10n.text(L10nKey::Checking)
    } else {
        l10n.text(L10nKey::Check)
    });
    btn.add_css_class("chaka-btn-secondary");
    btn.set_sensitive(!running);
    let st = Rc::clone(store);
    btn.connect_clicked(move |_| st.run_diag());
    head.append(&title);
    head.append(&btn);
    inner.append(&head);

    if let Some(res) = diag {
        if res.ok {
            let state = if res.is_exit_ip {
                l10n.text(L10nKey::Protected)
            } else {
                l10n.text(L10nKey::Direct)
            };
            let ip = res.client_ip.as_deref().unwrap_or("—");
            let geo = res.geo.as_deref().unwrap_or("");
            let line = format!("{state} · {ip} {geo} · {} ms", res.rtt_ms);
            let info_row = GtkBox::new(Orientation::Horizontal, 6);
            let lbl = Label::new(Some(line.trim()));
            lbl.add_css_class("chaka-caption");
            lbl.add_css_class("chaka-tabular");
            lbl.set_hexpand(true);
            lbl.set_halign(Align::Start);
            lbl.set_wrap(true);
            info_row.append(&lbl);

            if let Some(ip_s) = res.client_ip.clone().filter(|s| !s.is_empty()) {
                let copy = Button::with_label(l10n.text(L10nKey::CopyIp));
                copy.add_css_class("chaka-btn-ghost");
                let st2 = Rc::clone(store);
                let copied = l10n.text(L10nKey::Copied).to_string();
                copy.connect_clicked(move |_| {
                    copy_to_clipboard(&ip_s);
                    st2.show_toast(copied.clone());
                });
                info_row.append(&copy);
            }
            inner.append(&info_row);
        } else {
            let err_lbl = Label::new(Some(
                res.error_message
                    .as_deref()
                    .unwrap_or(l10n.text(L10nKey::CheckFailed)),
            ));
            err_lbl.add_css_class("chaka-caption");
            err_lbl.add_css_class("chaka-error");
            err_lbl.set_halign(Align::Start);
            err_lbl.set_wrap(true);
            inner.append(&err_lbl);
        }
    }
    card.append(&inner);
}

fn rebuild_tailnets_card(
    card: &GtkBox,
    store: &Rc<AppStore>,
    parent_win: &adw::Window,
    snap: &crate::protocol::StateSnapshot,
) {
    clear_children(card);
    let l10n = store.l10n();
    let inner = GtkBox::new(Orientation::Vertical, 6);
    inner.set_margin_start(12);
    inner.set_margin_end(12);
    inner.set_margin_top(10);
    inner.set_margin_bottom(10);

    let head = GtkBox::new(Orientation::Horizontal, 8);
    let title = Label::new(Some(l10n.text(L10nKey::ManageTailnets)));
    title.add_css_class("chaka-body");
    title.set_hexpand(true);
    title.set_halign(Align::Start);
    let add = Button::with_label(&format!("+ {}", l10n.text(L10nKey::Add)));
    add.add_css_class("chaka-btn-secondary");
    let st = Rc::clone(store);
    add.connect_clicked(move |_| st.request_open_tailnet());
    head.append(&title);
    head.append(&add);
    inner.append(&head);

    if snap.tailnets.is_empty() {
        let empty = Label::new(Some(l10n.text(L10nKey::TailnetEmptySettings)));
        empty.add_css_class("chaka-caption");
        empty.set_halign(Align::Start);
        inner.append(&empty);
    } else {
        for p in &snap.tailnets {
            let row = GtkBox::new(Orientation::Horizontal, 8);
            let txt = GtkBox::new(Orientation::Vertical, 1);
            txt.set_hexpand(true);
            let nm = Label::new(Some(&p.name));
            nm.add_css_class("chaka-body");
            nm.set_halign(Align::Start);
            let meta = p
                .ips
                .as_ref()
                .and_then(|v| v.first())
                .map(String::as_str)
                .or(p.status.as_deref())
                .unwrap_or("—");
            let sub = Label::new(Some(meta));
            sub.add_css_class("chaka-caption");
            sub.add_css_class("chaka-tabular");
            sub.set_halign(Align::Start);
            txt.append(&nm);
            txt.append(&sub);
            row.append(&txt);

            let active = p.active || snap.active_tailnet_id.as_deref() == Some(p.id.as_str());
            let toggle = Button::with_label(if active {
                l10n.text(L10nKey::Disconnect)
            } else {
                l10n.text(L10nKey::Connect)
            });
            toggle.add_css_class("chaka-btn-ghost");
            let st2 = Rc::clone(store);
            let id = p.id.clone();
            toggle.connect_clicked(move |_| {
                if active {
                    st2.disconnect_tailnet();
                } else {
                    st2.switch_tailnet(id.clone());
                }
            });
            row.append(&toggle);

            let rm = Button::with_label(l10n.text(L10nKey::Remove));
            rm.add_css_class("chaka-btn-danger");
            let st3 = Rc::clone(store);
            let id2 = p.id.clone();
            let nm_s = p.name.clone();
            let win_c = parent_win.clone();
            rm.connect_clicked(move |_| {
                let l = st3.l10n();
                let dlg = adw::AlertDialog::builder()
                    .heading(l.format(L10nKey::RemoveTailnetConfirmTitle, &[&nm_s]))
                    .body(l.text(L10nKey::RemoveTailnetConfirmBody))
                    .build();
                dlg.add_response("cancel", l.text(L10nKey::Cancel));
                dlg.add_response("remove", l.text(L10nKey::Remove));
                dlg.set_response_appearance("remove", adw::ResponseAppearance::Destructive);
                let st4 = Rc::clone(&st3);
                let id3 = id2.clone();
                dlg.connect_response(None, move |_, resp| {
                    if resp == "remove" {
                        st4.remove_tailnet(id3.clone());
                    }
                });
                dlg.present(Some(&win_c));
            });
            row.append(&rm);
            inner.append(&row);
        }
    }
    card.append(&inner);
}

fn rebuild_account_card(
    card: &GtkBox,
    store: &Rc<AppStore>,
    parent_win: &adw::Window,
    snap: &crate::protocol::StateSnapshot,
) {
    clear_children(card);
    let l10n = store.l10n();
    let inner = GtkBox::new(Orientation::Vertical, 8);
    inner.set_margin_start(12);
    inner.set_margin_end(12);
    inner.set_margin_top(10);
    inner.set_margin_bottom(10);

    if !snap.account.bound {
        let prompt = Label::new(Some(l10n.text(L10nKey::SignedOutSettingsPrompt)));
        prompt.add_css_class("chaka-meta");
        prompt.set_wrap(true);
        prompt.set_halign(Align::Start);
        let btn = Button::with_label(l10n.text(L10nKey::OpenSignIn));
        btn.add_css_class("chaka-btn-primary");
        btn.set_halign(Align::Start);
        let st = Rc::clone(store);
        let win_c = parent_win.clone();
        btn.connect_clicked(move |_| {
            win_c.set_visible(false);
            st.request_open_window();
        });
        inner.append(&prompt);
        inner.append(&btn);
        card.append(&inner);
        return;
    }

    let acc = &snap.account;
    inner.append(&kv_row(l10n.text(L10nKey::Account), acc.display_name()));
    if let Some(host) = acc.service_host() {
        inner.append(&kv_row(l10n.text(L10nKey::Service), &host));
    }
    if let Some(exp) = acc.expires_at.as_deref().filter(|s| !s.is_empty()) {
        inner.append(&kv_row(
            l10n.text(L10nKey::Account),
            &l10n.format(L10nKey::ExpiresPrefix, &[exp.get(..10).unwrap_or(exp)]),
        ));
    }
    if let Some(secs) = acc.update_interval_secs.filter(|s| *s > 0) {
        let sync_val = if secs >= 3600 {
            l10n.format(L10nKey::SyncEveryHours, &[&(secs / 3600).to_string()])
        } else {
            l10n.format(L10nKey::SyncEveryMinutes, &[&(secs / 60).max(1).to_string()])
        };
        inner.append(&kv_row(l10n.text(L10nKey::AutoSync), &sync_val));
    }

    let btns = GtkBox::new(Orientation::Horizontal, 8);
    btns.set_margin_top(6);
    let copy_info = Button::with_label(l10n.text(L10nKey::CopyInfo));
    copy_info.add_css_class("chaka-btn-secondary");
    let info_summary = format!(
        "Account: {}\nService: {}\nClient: v{} ({})",
        acc.display_name(),
        acc.service_host().unwrap_or_default(),
        identity::APP_VERSION,
        identity::platform_token()
    );
    {
        let st = Rc::clone(store);
        let copied = l10n.text(L10nKey::Copied).to_string();
        copy_info.connect_clicked(move |_| {
            copy_to_clipboard(&info_summary);
            st.show_toast(copied.clone());
        });
    }

    let sign_out = Button::with_label(l10n.text(L10nKey::SignOutEllipsis));
    sign_out.add_css_class("chaka-btn-danger");
    {
        let st = Rc::clone(store);
        let win_c = parent_win.clone();
        sign_out.connect_clicked(move |_| {
            let l = st.l10n();
            let dlg = adw::AlertDialog::builder()
                .heading(l.text(L10nKey::SignOutConfirmTitle))
                .body(l.text(L10nKey::SignOutConfirmBody))
                .build();
            dlg.add_response("cancel", l.text(L10nKey::Cancel));
            dlg.add_response("signout", l.text(L10nKey::SignOut));
            dlg.set_response_appearance("signout", adw::ResponseAppearance::Destructive);
            let st2 = Rc::clone(&st);
            dlg.connect_response(None, move |_, resp| {
                if resp == "signout" {
                    st2.unbind_account();
                }
            });
            dlg.present(Some(&win_c));
        });
    }

    btns.append(&copy_info);
    let sp = GtkBox::new(Orientation::Horizontal, 0);
    sp.set_hexpand(true);
    btns.append(&sp);
    btns.append(&sign_out);
    inner.append(&btns);
    card.append(&inner);
}

fn kv_row(label: &str, value: &str) -> GtkBox {
    let row = GtkBox::new(Orientation::Horizontal, 8);
    let k = Label::new(Some(label));
    k.add_css_class("chaka-meta");
    k.set_halign(Align::Start);
    k.set_hexpand(true);
    let v = Label::new(Some(value));
    v.add_css_class("chaka-body");
    v.add_css_class("chaka-tabular");
    v.set_halign(Align::End);
    v.set_selectable(true);
    row.append(&k);
    row.append(&v);
    row
}

fn make_tab_page() -> GtkBox {
    let b = GtkBox::new(Orientation::Vertical, 10);
    b.set_margin_start(14);
    b.set_margin_end(14);
    b.set_margin_top(4);
    b.set_margin_bottom(14);
    b
}

fn make_settings_row(first: bool) -> GtkBox {
    let row = GtkBox::new(Orientation::Horizontal, 10);
    row.add_css_class("chaka-settings-row");
    if first {
        row.add_css_class("chaka-settings-row-first");
    }
    row
}

fn wrap_scroll(child: GtkBox) -> ScrolledWindow {
    ScrolledWindow::builder()
        .hscrollbar_policy(PolicyType::Never)
        .vscrollbar_policy(PolicyType::Automatic)
        .child(&child)
        .build()
}
