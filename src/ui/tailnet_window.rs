//! Add Tailnet modal window supporting official Tailscale browser OAuth and Advanced auth key mode.

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{
    self as gtk, Align, Box as GtkBox, Button, Entry, Expander, Label, Orientation,
    PasswordEntry, Spinner, Stack, Switch,
};
use libadwaita as adw;
use libadwaita::prelude::*;

use crate::l10n::L10nKey;
use crate::platform;
use crate::protocol::{AddEmbeddedTailnetParams, StartTailnetLoginParams};
use crate::ui::main_window::copy_to_clipboard;
use crate::ui::state::AppStore;

pub struct TailnetWindow {
    pub window: adw::Window,
}

impl TailnetWindow {
    pub fn new(parent: &adw::ApplicationWindow, store: Rc<AppStore>) -> Self {
        let window = adw::Window::builder()
            .title("Add Tailnet")
            .transient_for(parent)
            .default_width(420)
            .default_height(460)
            .hide_on_close(true)
            .build();
        window.add_css_class("chaka-window");

        let root = GtkBox::new(Orientation::Vertical, 0);
        window.set_content(Some(&root));

        let header = adw::HeaderBar::new();
        header.add_css_class("chaka-headerbar");
        let title_lbl = Label::new(Some("Add Tailnet"));
        title_lbl.add_css_class("chaka-sheet-title");
        header.set_title_widget(Some(&title_lbl));
        root.append(&header);

        let stack = Stack::new();
        stack.set_vexpand(true);
        stack.set_margin_start(16);
        stack.set_margin_end(16);
        stack.set_margin_top(6);
        stack.set_margin_bottom(16);
        root.append(&stack);

        // --- Form View ---
        let form = GtkBox::new(Orientation::Vertical, 10);
        let subtitle = Label::new(None);
        subtitle.add_css_class("chaka-meta");
        subtitle.set_wrap(true);
        subtitle.set_halign(Align::Start);
        form.append(&subtitle);

        let err_lbl = Label::new(None);
        err_lbl.add_css_class("chaka-banner");
        err_lbl.add_css_class("chaka-banner-error");
        err_lbl.set_wrap(true);
        err_lbl.set_visible(false);
        form.append(&err_lbl);

        let name_lbl = Label::new(None);
        name_lbl.add_css_class("chaka-caption");
        name_lbl.set_halign(Align::Start);
        let name_entry = Entry::new();
        name_entry.add_css_class("chaka-entry");
        form.append(&name_lbl);
        form.append(&name_entry);

        let host_lbl = Label::new(None);
        host_lbl.add_css_class("chaka-caption");
        host_lbl.set_halign(Align::Start);
        let host_entry = Entry::new();
        host_entry.add_css_class("chaka-entry");
        form.append(&host_lbl);
        form.append(&host_entry);

        let accept_row = GtkBox::new(Orientation::Horizontal, 8);
        let accept_lbl = Label::new(None);
        accept_lbl.add_css_class("chaka-body");
        accept_lbl.set_hexpand(true);
        accept_lbl.set_halign(Align::Start);
        let accept_sw = Switch::new();
        accept_sw.set_active(true);
        accept_row.append(&accept_lbl);
        accept_row.append(&accept_sw);
        form.append(&accept_row);

        let oauth_btn = Button::with_label("Sign in with Tailscale");
        oauth_btn.add_css_class("chaka-btn-primary");
        form.append(&oauth_btn);

        // Collapsible Advanced section
        let adv_exp = Expander::new(Some("Advanced"));
        let adv_box = GtkBox::new(Orientation::Vertical, 8);
        adv_box.set_margin_top(6);

        let key_lbl = Label::new(None);
        key_lbl.add_css_class("chaka-caption");
        key_lbl.set_halign(Align::Start);
        let key_entry = PasswordEntry::new();
        key_entry.set_show_peek_icon(true);
        adv_box.append(&key_lbl);
        adv_box.append(&key_entry);

        let ctrl_lbl = Label::new(Some("Server URL (optional)"));
        ctrl_lbl.add_css_class("chaka-caption");
        ctrl_lbl.set_halign(Align::Start);
        let ctrl_entry = Entry::new();
        ctrl_entry.add_css_class("chaka-entry");
        ctrl_entry.set_placeholder_text(Some("https://..."));
        adv_box.append(&ctrl_lbl);
        adv_box.append(&ctrl_entry);

        let exit_lbl = Label::new(None);
        exit_lbl.add_css_class("chaka-caption");
        exit_lbl.set_halign(Align::Start);
        let exit_entry = Entry::new();
        exit_entry.add_css_class("chaka-entry");
        adv_box.append(&exit_lbl);
        adv_box.append(&exit_entry);

        let lan_row = GtkBox::new(Orientation::Horizontal, 8);
        let lan_lbl = Label::new(Some("Allow LAN access with exit node"));
        lan_lbl.add_css_class("chaka-caption");
        lan_lbl.set_hexpand(true);
        lan_lbl.set_halign(Align::Start);
        let lan_sw = Switch::new();
        lan_row.append(&lan_lbl);
        lan_row.append(&lan_sw);
        adv_box.append(&lan_row);

        let routes_lbl = Label::new(Some("Subnet routes (comma-separated)"));
        routes_lbl.add_css_class("chaka-caption");
        routes_lbl.set_halign(Align::Start);
        let routes_entry = Entry::new();
        routes_entry.add_css_class("chaka-entry");
        routes_entry.set_placeholder_text(Some("10.0.0.0/24, 192.168.1.0/24"));
        adv_box.append(&routes_lbl);
        adv_box.append(&routes_entry);

        let add_adv_btn = Button::with_label("Add");
        add_adv_btn.add_css_class("chaka-btn-secondary");
        adv_box.append(&add_adv_btn);

        adv_exp.set_child(Some(&adv_box));
        form.append(&adv_exp);
        stack.add_named(&form, Some("form"));

        // --- Waiting View ---
        let wait_box = GtkBox::new(Orientation::Vertical, 12);
        wait_box.set_valign(Align::Center);
        let spinner = Spinner::new();
        spinner.set_spinning(true);
        spinner.set_size_request(28, 28);
        let wait_title = Label::new(None);
        wait_title.add_css_class("chaka-headline");
        wait_title.set_justify(gtk::Justification::Center);
        wait_title.set_wrap(true);
        let wait_body = Label::new(None);
        wait_body.add_css_class("chaka-meta");
        wait_body.set_justify(gtk::Justification::Center);
        wait_body.set_wrap(true);
        let open_browser_btn = Button::with_label("Open Browser");
        open_browser_btn.add_css_class("chaka-btn-primary");
        let copy_link_btn = Button::with_label("Copy Link");
        copy_link_btn.add_css_class("chaka-btn-secondary");
        let cancel_btn = Button::with_label("Cancel Sign-In");
        cancel_btn.add_css_class("chaka-btn-ghost");
        wait_box.append(&spinner);
        wait_box.append(&wait_title);
        wait_box.append(&wait_body);
        wait_box.append(&open_browser_btn);
        wait_box.append(&copy_link_btn);
        wait_box.append(&cancel_btn);
        stack.add_named(&wait_box, Some("waiting"));

        let pending_url: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
        let pending_id: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
        let was_waiting = Rc::new(RefCell::new(false));

        {
            let st = Rc::clone(&store);
            let nm = name_entry.clone();
            let hs = host_entry.clone();
            let ac = accept_sw.clone();
            let ex = exit_entry.clone();
            let ln = lan_sw.clone();
            let rt = routes_entry.clone();
            oauth_btn.connect_clicked(move |_| {
                st.start_tailnet_oauth(StartTailnetLoginParams {
                    name: non_empty(&nm.text()),
                    hostname: non_empty(&hs.text()),
                    accept_routes: ac.is_active(),
                    exit_node: non_empty(&ex.text()),
                    exit_node_allow_lan_access: ln.is_active(),
                    subnet_routes: parse_routes(&rt.text()),
                });
            });
        }
        {
            let st = Rc::clone(&store);
            let nm = name_entry.clone();
            let hs = host_entry.clone();
            let ky = key_entry.clone();
            let ct = ctrl_entry.clone();
            let ac = accept_sw.clone();
            let ex = exit_entry.clone();
            let ln = lan_sw.clone();
            let rt = routes_entry.clone();
            add_adv_btn.connect_clicked(move |_| {
                let auth_key = non_empty(&ky.text());
                let name = non_empty(&nm.text());
                if auth_key.is_some() && name.is_none() {
                    let msg = st.l10n().text(L10nKey::TailnetNameRequiredForKey).to_string();
                    st.data.borrow_mut().tailnet_modal_error = Some(msg);
                    st.notify();
                    return;
                }
                st.add_tailnet_advanced(AddEmbeddedTailnetParams {
                    name: name.unwrap_or_else(|| "Tailnet".into()),
                    hostname: non_empty(&hs.text()),
                    auth_key,
                    control_url: non_empty(&ct.text()),
                    accept_routes: ac.is_active(),
                    exit_node: non_empty(&ex.text()),
                    exit_node_allow_lan_access: ln.is_active(),
                    subnet_routes: parse_routes(&rt.text()),
                });
            });
        }
        {
            let u = Rc::clone(&pending_url);
            open_browser_btn.connect_clicked(move |_| {
                if let Some(url) = u.borrow().as_deref() {
                    platform::open_external_https(url);
                }
            });
        }
        {
            let u = Rc::clone(&pending_url);
            let st = Rc::clone(&store);
            copy_link_btn.connect_clicked(move |_| {
                if let Some(url) = u.borrow().as_deref() {
                    copy_to_clipboard(url);
                    st.show_toast(st.l10n().text(L10nKey::Copied).to_string());
                }
            });
        }
        {
            let id_r = Rc::clone(&pending_id);
            let st = Rc::clone(&store);
            cancel_btn.connect_clicked(move |_| {
                if let Some(id) = id_r.borrow().clone() {
                    st.cancel_tailnet_login(id);
                }
            });
        }

        let win_c = window.clone();
        {
            let st = Rc::clone(&store);
            store.add_listener(move || {
                let l10n = st.l10n();
                title_lbl.set_text(l10n.text(L10nKey::AddTailnetTitle));
                win_c.set_title(Some(l10n.text(L10nKey::AddTailnetTitle)));
                subtitle.set_text(l10n.text(L10nKey::TailnetOAuthSubtitle));
                name_lbl.set_text(l10n.text(L10nKey::FieldName));
                name_entry.set_placeholder_text(Some(l10n.text(L10nKey::FieldNameOptionalPlaceholder)));
                host_lbl.set_text(l10n.text(L10nKey::FieldHostname));
                host_entry.set_placeholder_text(Some(l10n.text(L10nKey::FieldHostnamePlaceholder)));
                accept_lbl.set_text(l10n.text(L10nKey::AcceptSubnetRoutes));
                oauth_btn.set_label(l10n.text(L10nKey::SignInWithTailscale));
                adv_exp.set_label(Some(l10n.text(L10nKey::AdvancedOptions)));
                key_lbl.set_text(l10n.text(L10nKey::FieldAuthKey));
                key_entry.set_placeholder_text(Some(l10n.text(L10nKey::FieldAuthKeyPlaceholder)));
                exit_lbl.set_text(l10n.text(L10nKey::FieldExitNode));
                exit_entry.set_placeholder_text(Some(l10n.text(L10nKey::FieldExitNodePlaceholder)));
                add_adv_btn.set_label(l10n.text(L10nKey::Add));
                wait_title.set_text(l10n.text(L10nKey::WaitingForTailscaleSignIn));
                wait_body.set_text(l10n.text(L10nKey::WaitingForTailscaleSignInBody));
                open_browser_btn.set_label(l10n.text(L10nKey::OpenBrowser));
                copy_link_btn.set_label(l10n.text(L10nKey::CopyLink));
                cancel_btn.set_label(l10n.text(L10nKey::CancelSignIn));

                let (pending, err, busy) = {
                    let d = st.data.borrow();
                    (
                        d.pending_tailnet_auth.clone(),
                        d.tailnet_modal_error.clone(),
                        d.is_busy,
                    )
                };
                oauth_btn.set_sensitive(!busy);
                add_adv_btn.set_sensitive(!busy);

                if let Some(e) = &err {
                    err_lbl.set_text(e);
                    err_lbl.set_visible(true);
                } else {
                    err_lbl.set_visible(false);
                }

                if let Some(p) = pending {
                    *was_waiting.borrow_mut() = true;
                    *pending_id.borrow_mut() = Some(p.id);
                    *pending_url.borrow_mut() = p.auth_url;
                    open_browser_btn.set_sensitive(pending_url.borrow().is_some());
                    copy_link_btn.set_sensitive(pending_url.borrow().is_some());
                    stack.set_visible_child_name("waiting");
                } else {
                    if *was_waiting.borrow() && err.is_none() && win_c.is_visible() {
                        win_c.set_visible(false);
                    }
                    *was_waiting.borrow_mut() = false;
                    *pending_id.borrow_mut() = None;
                    *pending_url.borrow_mut() = None;
                    stack.set_visible_child_name("form");
                }
            });
        }

        Self { window }
    }
}

fn non_empty(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn parse_routes(raw: &str) -> Option<Vec<String>> {
    let items: Vec<String> = raw
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    if items.is_empty() {
        None
    } else {
        Some(items)
    }
}
