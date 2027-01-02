//! Native WebKitGTK 6.0 H5 announcement dialog with Obsidian Indigo tokens and window.chaka bridge.

use std::rc::Rc;

use gtk4::gdk::RGBA;
use gtk4::prelude::*;
use gtk4::{
    self as gtk, Align, Box as GtkBox, Button, Label, Orientation, ProgressBar, Stack,
};
use libadwaita as adw;
use libadwaita::prelude::*;
use webkit6::prelude::*;
use webkit6::{
    NavigationPolicyDecision, NetworkSession, PolicyDecisionType, UserContentInjectedFrames,
    UserContentManager, UserScript, UserScriptInjectionTime, WebView,
};

use crate::identity;
use crate::l10n::L10nKey;
use crate::platform;
use crate::protocol::{is_safe_https_url, AnnouncementInfo};
use crate::ui::state::AppStore;

pub fn present_announcement(
    parent: &adw::ApplicationWindow,
    store: Rc<AppStore>,
    ann: AnnouncementInfo,
) {
    let Some(valid_url) = ann.valid_url().map(str::to_string) else {
        store.dismiss_announcement(&ann.id);
        return;
    };

    let l10n = store.l10n();
    let initial_title = ann
        .title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(l10n.text(L10nKey::AnnouncementDefaultTitle))
        .to_string();

    let window = adw::Window::builder()
        .title(&initial_title)
        .transient_for(parent)
        .default_width(ann.resolved_width())
        .default_height(ann.resolved_height())
        .destroy_with_parent(true)
        .build();
    window.add_css_class("chaka-window");

    let root = GtkBox::new(Orientation::Vertical, 0);
    window.set_content(Some(&root));

    let header = adw::HeaderBar::new();
    header.add_css_class("chaka-headerbar");
    let title_lbl = Label::new(Some(&initial_title));
    title_lbl.add_css_class("chaka-sheet-title");
    title_lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
    header.set_title_widget(Some(&title_lbl));

    let reload_btn = Button::from_icon_name("view-refresh-symbolic");
    reload_btn.add_css_class("chaka-btn-ghost");
    reload_btn.set_tooltip_text(Some(l10n.text(L10nKey::ReloadPage)));
    header.pack_end(&reload_btn);

    let ext_btn = Button::from_icon_name("external-link-symbolic");
    ext_btn.add_css_class("chaka-btn-ghost");
    ext_btn.set_tooltip_text(Some(l10n.text(L10nKey::OpenInBrowser)));
    header.pack_end(&ext_btn);
    root.append(&header);

    let progress = ProgressBar::new();
    progress.add_css_class("chaka-quota");
    progress.set_visible(false);
    root.append(&progress);

    let stack = Stack::new();
    stack.set_vexpand(true);
    stack.set_hexpand(true);
    root.append(&stack);

    // Ephemeral session + injected Obsidian Indigo tokens + window.chaka bridge
    let session = NetworkSession::new_ephemeral();
    let ucm = UserContentManager::new();
    let ver_json = serde_json::to_string(identity::APP_VERSION).unwrap_or_else(|_| "\"0.2.0\"".into());
    let loc_json = serde_json::to_string(l10n.locale.tag()).unwrap_or_else(|_| "\"en\"".into());
    let bridge_js = format!(
        r#"(function() {{
  try {{
    if (!document.querySelector('meta[name="color-scheme"]')) {{
      var meta = document.createElement('meta');
      meta.name = 'color-scheme';
      meta.content = 'dark';
      (document.head || document.documentElement).appendChild(meta);
    }}
    var root = document.documentElement.style;
    root.setProperty('--chaka-canvas', '#0E1320');
    root.setProperty('--chaka-surface', '#161D2E');
    root.setProperty('--chaka-text', '#F4F7FC');
    root.setProperty('--chaka-muted', '#ABB7CD');
    root.setProperty('--chaka-accent', '#4E77CE');
    window.chaka = Object.freeze({{
      version: {ver_json},
      locale: {loc_json},
      close: function() {{
        window.webkit.messageHandlers.chakaBridge.postMessage({{ action: 'close' }});
      }},
      openExternal: function(url) {{
        window.webkit.messageHandlers.chakaBridge.postMessage({{ action: 'openExternal', url: String(url || '') }});
      }}
    }});
  }} catch (e) {{}}
}})();"#
    );
    let script = UserScript::new(
        &bridge_js,
        UserContentInjectedFrames::TopFrame,
        UserScriptInjectionTime::Start,
        &[],
        &[],
    );
    ucm.add_script(&script);
    ucm.register_script_message_handler("chakaBridge", None);

    let web_view = WebView::builder()
        .network_session(&session)
        .user_content_manager(&ucm)
        .vexpand(true)
        .hexpand(true)
        .build();
    web_view.set_background_color(&RGBA::new(0.055, 0.075, 0.125, 1.0)); // #0E1320
    if let Some(settings) = WebViewExt::settings(&web_view) {
        settings.set_user_agent_with_application_details(Some("Chaka"), Some(identity::APP_VERSION));
        settings.set_enable_developer_extras(false);
    }

    stack.add_named(&web_view, Some("web"));

    // Fallback error overlay
    let err_box = GtkBox::new(Orientation::Vertical, 10);
    err_box.set_valign(Align::Center);
    err_box.set_halign(Align::Center);
    err_box.set_margin_start(24);
    err_box.set_margin_end(24);
    let err_lbl = Label::new(Some(l10n.text(L10nKey::FailedToLoadPage)));
    err_lbl.add_css_class("chaka-headline");
    let err_detail = Label::new(None);
    err_detail.add_css_class("chaka-caption");
    err_detail.set_wrap(true);
    let retry_btn = Button::with_label(l10n.text(L10nKey::ReloadPage));
    retry_btn.add_css_class("chaka-btn-primary");
    err_box.append(&err_lbl);
    err_box.append(&err_detail);
    err_box.append(&retry_btn);
    stack.add_named(&err_box, Some("error"));

    // Bridge handler: close / openExternal
    {
        let st = Rc::clone(&store);
        let ann_id = ann.id.clone();
        let win_weak = window.downgrade();
        ucm.connect_script_message_received(Some("chakaBridge"), move |_, val| {
            let Some(json_str) = val.to_json(0) else {
                return;
            };
            let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&json_str) else {
                return;
            };
            match parsed.get("action").and_then(|v| v.as_str()) {
                Some("close") => {
                    st.dismiss_announcement(&ann_id);
                    if let Some(w) = win_weak.upgrade() {
                        w.close();
                    }
                }
                Some("openExternal") => {
                    if let Some(u) = parsed.get("url").and_then(|v| v.as_str()) {
                        platform::open_external_https(u);
                    }
                }
                _ => {}
            }
        });
    }

    // Navigation policy: handle chaka:// / asumi:// deep links and cross-origin external HTTPS.
    let initial_host = extract_host(&valid_url);
    {
        let st = Rc::clone(&store);
        let home_host = initial_host.clone();
        web_view.connect_decide_policy(move |_, decision, decision_type| {
            if !matches!(
                decision_type,
                PolicyDecisionType::NavigationAction | PolicyDecisionType::NewWindowAction
            ) {
                return false;
            }
            let Some(nav) = decision.downcast_ref::<NavigationPolicyDecision>() else {
                return false;
            };
            let Some(mut action) = nav.navigation_action() else {
                return false;
            };
            let Some(req) = action.request() else {
                return false;
            };
            let Some(uri) = req.uri() else {
                decision.ignore();
                return true;
            };
            let uri_str = uri.to_string();
            let lower = uri_str.to_ascii_lowercase();
            if lower.starts_with("chaka://") || lower.starts_with("asumi://") {
                st.handle_deep_link(&uri_str);
                decision.ignore();
                return true;
            }
            if lower.starts_with("about:") {
                decision.use_();
                return true;
            }
            if !is_safe_https_url(&uri_str) {
                decision.ignore();
                return true;
            }
            if decision_type == PolicyDecisionType::NewWindowAction {
                platform::open_external_https(&uri_str);
                decision.ignore();
                return true;
            }
            let target_host = extract_host(&uri_str);
            if home_host.is_some()
                && target_host.is_some()
                && target_host != home_host
                && action.is_user_gesture()
            {
                platform::open_external_https(&uri_str);
                decision.ignore();
                return true;
            }
            decision.use_();
            true
        });
    }

    {
        let p = progress.clone();
        web_view.connect_estimated_load_progress_notify(move |wv| {
            let v = wv.estimated_load_progress();
            p.set_fraction(v);
            p.set_visible(v > 0.0 && v < 1.0);
        });
    }
    {
        let t = title_lbl.clone();
        let w = window.clone();
        let has_explicit = ann
            .title
            .as_deref()
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        web_view.connect_title_notify(move |wv| {
            if !has_explicit {
                if let Some(title) = WebViewExt::title(wv) {
                    let s = title.trim();
                    if !s.is_empty() {
                        t.set_text(s);
                        w.set_title(Some(s));
                    }
                }
            }
        });
    }
    {
        let s = stack.clone();
        let d = err_detail.clone();
        web_view.connect_load_failed(move |_, _, _, err| {
            d.set_text(err.message());
            s.set_visible_child_name("error");
            true
        });
    }

    {
        let wv = web_view.clone();
        let s = stack.clone();
        let u = valid_url.clone();
        reload_btn.connect_clicked(move |_| {
            s.set_visible_child_name("web");
            wv.load_uri(&u);
        });
    }
    {
        let wv = web_view.clone();
        let s = stack.clone();
        let u = valid_url.clone();
        retry_btn.connect_clicked(move |_| {
            s.set_visible_child_name("web");
            wv.load_uri(&u);
        });
    }
    {
        let u = valid_url.clone();
        ext_btn.connect_clicked(move |_| {
            platform::open_external_https(&u);
        });
    }

    // Footer "Got it" button when dismissible
    if ann.dismissible {
        let footer = GtkBox::new(Orientation::Horizontal, 8);
        footer.add_css_class("chaka-footer");
        let sp = GtkBox::new(Orientation::Horizontal, 0);
        sp.set_hexpand(true);
        let got_it = Button::with_label(l10n.text(L10nKey::GotIt));
        got_it.add_css_class("chaka-btn-primary");
        let st = Rc::clone(&store);
        let ann_id = ann.id.clone();
        let win_weak = window.downgrade();
        got_it.connect_clicked(move |_| {
            st.dismiss_announcement(&ann_id);
            if let Some(w) = win_weak.upgrade() {
                w.close();
            }
        });
        footer.append(&sp);
        footer.append(&got_it);
        root.append(&footer);
    }

    {
        let st = Rc::clone(&store);
        let ann_id = ann.id.clone();
        let dismissible = ann.dismissible;
        window.connect_close_request(move |_| {
            if dismissible {
                st.dismiss_announcement(&ann_id);
            } else {
                let mut d = st.data.borrow_mut();
                if d.active_announcement_id.as_deref() == Some(ann_id.as_str()) {
                    d.active_announcement_id = None;
                }
            }
            gtk::glib::Propagation::Proceed
        });
    }

    stack.set_visible_child_name("web");
    web_view.load_uri(&valid_url);
    window.present();
}

fn extract_host(url: &str) -> Option<String> {
    let trimmed = url.trim();
    let rest = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("HTTPS://"))?;
    let host_port = rest.split('/').next()?.split('?').next()?;
    let host = host_port.split(':').next()?.trim().to_ascii_lowercase();
    if host.is_empty() {
        None
    } else {
        Some(host)
    }
}
