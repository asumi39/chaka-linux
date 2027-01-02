//! V2-2d Obsidian Indigo GTK4/Libadwaita stylesheet and Cairo vector components.

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{CssProvider, DrawingArea, Orientation};

use crate::l10n::{L10n, L10nKey, ResolvedLocale};
use crate::protocol::{ByteFormat, DailyTrafficPoint, TrayState};

pub const CHAKA_CSS: &str = r#"
window.chaka-window,
.chaka-window {
    background-color: #0E1320;
    color: #F4F7FC;
    font-size: 13px;
}

headerbar.chaka-headerbar {
    background-color: #0E1320;
    border-bottom: none;
    box-shadow: none;
    min-height: 36px;
    padding: 0 8px;
}

.chaka-topbar {
    background-color: #0E1320;
    padding: 6px 12px 4px 14px;
    border-bottom: 1px solid rgba(255, 255, 255, 0.06);
}

.chaka-canvas {
    background-color: #0E1320;
}

.chaka-card {
    background-color: #161D2E;
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: 10px;
}

.chaka-card-subtle {
    background-color: #131A29;
    border: 1px solid rgba(255, 255, 255, 0.07);
    border-radius: 10px;
}

.chaka-card-well {
    background-color: #1E273C;
    border: 1px solid rgba(255, 255, 255, 0.14);
    border-radius: 8px;
}

.chaka-title {
    font-size: 20px;
    font-weight: 600;
    color: #F4F7FC;
}

.chaka-sheet-title {
    font-size: 16px;
    font-weight: 600;
    color: #F4F7FC;
}

.chaka-headline {
    font-size: 15px;
    font-weight: 600;
    color: #F4F7FC;
}

.chaka-body {
    font-size: 13px;
    font-weight: 500;
    color: #F4F7FC;
}

.chaka-meta {
    font-size: 12px;
    color: #A6B2C8;
}

.chaka-caption {
    font-size: 11px;
    color: #808CA6;
}

.chaka-accent {
    color: #6E96E8;
}

.chaka-glacier {
    color: #41D1E0;
}

.chaka-ok {
    color: #3ECF8E;
}

.chaka-warn {
    color: #F0B429;
}

.chaka-error {
    color: #EF7A82;
}

.chaka-tabular {
    font-feature-settings: "tnum";
}

.chaka-dot {
    min-width: 8px;
    min-height: 8px;
    border-radius: 999px;
}

.chaka-dot-off {
    background-color: #808CA6;
}

.chaka-dot-proxy {
    background-color: #4E77CE;
}

.chaka-dot-tailnet {
    background-color: #41D1E0;
}

button.chaka-btn-primary {
    background-image: none;
    background-color: #3A60B5;
    color: #FFFFFF;
    border: 1px solid rgba(110, 150, 232, 0.35);
    border-radius: 8px;
    font-size: 13px;
    font-weight: 600;
    padding: 5px 12px;
    box-shadow: none;
}

button.chaka-btn-primary:hover {
    background-color: #4E77CE;
}

button.chaka-btn-primary:disabled {
    opacity: 0.55;
}

button.chaka-btn-secondary {
    background-image: none;
    background-color: #1E273C;
    color: #F4F7FC;
    border: 1px solid rgba(255, 255, 255, 0.16);
    border-radius: 8px;
    font-size: 12px;
    font-weight: 500;
    padding: 5px 10px;
    box-shadow: none;
}

button.chaka-btn-secondary:hover {
    background-color: #27324D;
}

button.chaka-btn-ghost {
    background-image: none;
    background-color: transparent;
    color: #A6B2C8;
    border: 1px solid transparent;
    border-radius: 8px;
    padding: 3px 7px;
    box-shadow: none;
}

button.chaka-btn-ghost:hover {
    background-color: #1E273C;
    color: #F4F7FC;
}

button.chaka-btn-danger {
    background-image: none;
    background-color: rgba(239, 122, 130, 0.14);
    color: #EF7A82;
    border: 1px solid rgba(239, 122, 130, 0.35);
    border-radius: 8px;
    font-size: 12px;
    font-weight: 600;
    padding: 5px 10px;
    box-shadow: none;
}

button.chaka-btn-danger:hover {
    background-color: rgba(239, 122, 130, 0.24);
}

.chaka-banner {
    border-radius: 8px;
    padding: 6px 10px;
    font-size: 12px;
}

.chaka-banner-error {
    background-color: rgba(239, 122, 130, 0.13);
    border: 1px solid rgba(239, 122, 130, 0.35);
    color: #F8B4B8;
}

.chaka-banner-warn {
    background-color: rgba(240, 180, 41, 0.13);
    border: 1px solid rgba(240, 180, 41, 0.35);
    color: #F7D388;
}

.chaka-banner-accent {
    background-color: rgba(78, 119, 206, 0.16);
    border: 1px solid rgba(110, 150, 232, 0.38);
    color: #D8E4FA;
}

.chaka-chip {
    background-image: none;
    background-color: #1E273C;
    color: #A6B2C8;
    border: 1px solid rgba(255, 255, 255, 0.10);
    border-radius: 8px;
    padding: 2px 8px;
    font-size: 11px;
    font-weight: 500;
    min-height: 24px;
    box-shadow: none;
}

.chaka-chip:hover {
    color: #F4F7FC;
    border-color: rgba(255, 255, 255, 0.22);
}

.chaka-chip-active {
    background-color: rgba(65, 209, 224, 0.14);
    color: #41D1E0;
    border-color: rgba(65, 209, 224, 0.45);
}

.chaka-chip-warn {
    background-color: rgba(240, 180, 41, 0.14);
    color: #F0B429;
    border-color: rgba(240, 180, 41, 0.40);
}

.chaka-group-header {
    font-size: 11px;
    font-weight: 500;
    color: #808CA6;
    padding: 6px 10px 3px 10px;
}

.chaka-node-row {
    background-color: transparent;
    border-top: 1px solid rgba(255, 255, 255, 0.06);
    min-height: 33px;
    padding: 0 10px 0 0;
}

.chaka-node-row:hover {
    background-color: rgba(30, 39, 60, 0.72);
}

.chaka-node-selected {
    background-color: rgba(78, 119, 206, 0.14);
}

.chaka-node-selected:hover {
    background-color: rgba(78, 119, 206, 0.20);
}

.chaka-sel-bar {
    min-width: 3px;
    background-color: transparent;
}

.chaka-sel-bar-active {
    background-color: #4E77CE;
}

.chaka-tag {
    font-size: 10px;
    color: #A6B2C8;
    background-color: rgba(255, 255, 255, 0.06);
    border-radius: 5px;
    padding: 1px 5px;
}

.latency-positive {
    color: #3ECF8E;
}

.latency-warning {
    color: #F0B429;
}

.latency-slow {
    color: #F0883E;
}

.latency-danger {
    color: #EF7A82;
}

.chaka-footer {
    background-color: #0E1320;
    border-top: 1px solid rgba(255, 255, 255, 0.08);
    padding: 6px 12px;
}

.chaka-seg-track {
    background-color: #161D2E;
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: 8px;
    padding: 2px;
}

button.chaka-seg-btn {
    background-image: none;
    background-color: transparent;
    color: #808CA6;
    border: 1px solid transparent;
    border-radius: 6px;
    font-size: 12px;
    font-weight: 500;
    padding: 2px 10px;
    min-height: 24px;
    box-shadow: none;
}

button.chaka-seg-btn:hover {
    color: #F4F7FC;
}

button.chaka-seg-active {
    background-color: #1E273C;
    color: #F4F7FC;
    border-color: rgba(255, 255, 255, 0.16);
}

button.chaka-seg-active-tun {
    background-color: rgba(65, 209, 224, 0.14);
    color: #41D1E0;
    border-color: rgba(65, 209, 224, 0.42);
}

entry.chaka-entry {
    background-color: #0E1320;
    color: #F4F7FC;
    border: 1px solid rgba(255, 255, 255, 0.16);
    border-radius: 8px;
    padding: 4px 10px;
    min-height: 32px;
}

entry.chaka-entry:focus-within {
    border-color: #4E77CE;
    outline: none;
}

progressbar.chaka-quota trough {
    min-height: 4px;
    border-radius: 999px;
    background-color: rgba(255, 255, 255, 0.09);
    border: none;
}

progressbar.chaka-quota progress {
    min-height: 4px;
    border-radius: 999px;
    background-color: #4E77CE;
    border: none;
}

progressbar.chaka-quota-warn progress {
    background-color: #F0B429;
}

progressbar.chaka-quota-error progress {
    background-color: #EF7A82;
}

.chaka-settings-row {
    padding: 8px 12px;
    border-top: 1px solid rgba(255, 255, 255, 0.06);
}

.chaka-settings-row-first {
    border-top: none;
}

.chaka-log-scroller {
    background-color: #0A0F1A;
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: 8px;
}

textview.chaka-log-view,
textview.chaka-log-view text {
    background-color: #0A0F1A;
    color: #D8E0F0;
    font-family: monospace;
    font-size: 11px;
}

.chaka-pill-live {
    background-color: rgba(62, 207, 142, 0.14);
    color: #3ECF8E;
    border: 1px solid rgba(62, 207, 142, 0.35);
    border-radius: 999px;
    padding: 1px 8px;
    font-size: 11px;
    font-weight: 600;
}

.chaka-pill-paused {
    background-color: rgba(240, 180, 41, 0.14);
    color: #F0B429;
    border: 1px solid rgba(240, 180, 41, 0.35);
    border-radius: 999px;
    padding: 1px 8px;
    font-size: 11px;
    font-weight: 600;
}

.chaka-stat-bar {
    background-color: #131A29;
    border: 1px solid rgba(255, 255, 255, 0.07);
    border-radius: 8px;
    padding: 6px 10px;
    font-family: monospace;
    font-size: 11px;
    color: #A6B2C8;
}

popover.chaka-popover > contents {
    background-color: #161D2E;
    color: #F4F7FC;
    border: 1px solid rgba(255, 255, 255, 0.14);
    border-radius: 10px;
    padding: 6px;
}

.chaka-clickable-version {
    color: #A6B2C8;
    font-size: 12px;
    font-feature-settings: "tnum";
}
"#;

pub fn install_css() {
    let provider = CssProvider::new();
    provider.load_from_string(CHAKA_CSS);
    if let Some(display) = gtk4::gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

/// D4-symmetric stepped Chakana emblem rendered directly in Cairo for crisp HiDPI edges.
pub fn build_chakana_emblem(size: i32, state: Rc<RefCell<TrayState>>) -> DrawingArea {
    let area = DrawingArea::new();
    area.set_content_width(size);
    area.set_content_height(size);
    area.set_valign(gtk4::Align::Center);
    area.set_halign(gtk4::Align::Center);
    area.set_draw_func(move |_w, cr, width, height| {
        let s = width.min(height) as f64;
        let current = *state.borrow();
        let cx = width as f64 / 2.0;
        let cy = height as f64 / 2.0;

        // Dial well circle
        let r = (s / 2.0) - 1.0;
        cr.arc(cx, cy, r, 0.0, std::f64::consts::TAU);
        cr.set_source_rgba(0.118, 0.153, 0.235, 1.0); // #1E273C
        let _ = cr.fill_preserve();

        match current {
            TrayState::Off => cr.set_source_rgba(0.502, 0.549, 0.651, 0.35),
            TrayState::Proxy => cr.set_source_rgba(0.306, 0.467, 0.808, 0.90),
            TrayState::ProxyTailnet => cr.set_source_rgba(0.255, 0.820, 0.878, 0.95),
        }
        cr.set_line_width(1.5);
        let _ = cr.stroke();

        // Stepped Chakana silhouette in normalized 24x24 coordinates
        let icon_scale = (s * 0.58) / 24.0;
        let ox = cx - 12.0 * icon_scale;
        let oy = cy - 12.0 * icon_scale;
        cr.save().ok();
        cr.translate(ox, oy);
        cr.scale(icon_scale, icon_scale);

        let pts: &[(f64, f64)] = &[
            (8.6, 2.0),
            (15.4, 2.0),
            (15.4, 5.2),
            (18.8, 5.2),
            (18.8, 8.6),
            (22.0, 8.6),
            (22.0, 15.4),
            (18.8, 15.4),
            (18.8, 18.8),
            (15.4, 18.8),
            (15.4, 22.0),
            (8.6, 22.0),
            (8.6, 18.8),
            (5.2, 18.8),
            (5.2, 15.4),
            (2.0, 15.4),
            (2.0, 8.6),
            (5.2, 8.6),
            (5.2, 5.2),
            (8.6, 5.2),
        ];

        cr.new_path();
        if let Some((fx, fy)) = pts.first() {
            cr.move_to(*fx, *fy);
            for (x, y) in &pts[1..] {
                cr.line_to(*x, *y);
            }
            cr.close_path();
        }

        // Inner square cutout via even-odd fill rule
        cr.new_sub_path();
        cr.rectangle(9.1, 9.1, 5.8, 5.8);
        cr.set_fill_rule(gtk4::cairo::FillRule::EvenOdd);

        match current {
            TrayState::Off => {
                cr.set_source_rgba(0.502, 0.549, 0.651, 0.90);
                cr.set_line_width(1.6);
                let _ = cr.stroke();
            }
            TrayState::Proxy => {
                cr.set_source_rgba(0.957, 0.969, 0.988, 1.0); // #F4F7FC
                let _ = cr.fill();
            }
            TrayState::ProxyTailnet => {
                cr.set_source_rgba(0.957, 0.969, 0.988, 1.0);
                let _ = cr.fill();
                cr.new_path();
                cr.arc(12.0, 12.0, 2.05, 0.0, std::f64::consts::TAU);
                cr.set_source_rgba(0.255, 0.820, 0.878, 1.0); // #41D1E0
                let _ = cr.fill();
            }
        }
        cr.restore().ok();
    });
    area
}

/// 14-day vertical bar strip anchored on a 1px hairline baseline with peak readout.
pub fn build_daily_activity_strip(
    points: &[DailyTrafficPoint],
    expires_at: Option<&str>,
    locale: ResolvedLocale,
) -> gtk4::Box {
    let l10n = L10n::new(locale);
    let container = gtk4::Box::new(Orientation::Vertical, 3);

    let data: Vec<DailyTrafficPoint> = if points.len() > 14 {
        points[points.len() - 14..].to_vec()
    } else {
        points.to_vec()
    };
    let peak = data.iter().map(|p| p.total_bytes()).max().unwrap_or(0);

    let bars_box = gtk4::Box::new(Orientation::Horizontal, 3);
    bars_box.set_homogeneous(true);
    bars_box.set_height_request(28);

    if data.is_empty() {
        let lbl = gtk4::Label::new(Some(l10n.text(L10nKey::NoRecentUsage)));
        lbl.add_css_class("chaka-caption");
        lbl.set_halign(gtk4::Align::Start);
        container.append(&lbl);
    } else {
        let pad_count = 14usize.saturating_sub(data.len());
        let mut padded: Vec<Option<DailyTrafficPoint>> = vec![None; pad_count];
        for pt in data {
            padded.push(Some(pt));
        }

        for slot in padded {
            let total = slot.as_ref().map(|p| p.total_bytes()).unwrap_or(0);
            let bar_area = DrawingArea::new();
            bar_area.set_content_height(26);
            bar_area.set_hexpand(true);
            if let Some(pt) = &slot {
                let day_short = pt.day.get(5..10).unwrap_or(&pt.day);
                let tip = format!("{day_short}  {}", ByteFormat::human(total));
                bar_area.set_tooltip_text(Some(&tip));
            }
            let ratio = if peak > 0 && total > 0 {
                (total as f64 / peak as f64).clamp(0.12, 1.0)
            } else {
                0.0
            };
            bar_area.set_draw_func(move |_w, cr, width, height| {
                let w = width as f64;
                let h = height as f64;
                // Baseline
                cr.set_source_rgba(1.0, 1.0, 1.0, 0.10);
                cr.rectangle(0.0, h - 1.0, w, 1.0);
                let _ = cr.fill();

                if ratio <= 0.0 {
                    // Zero-byte faint tick
                    cr.set_source_rgba(1.0, 1.0, 1.0, 0.14);
                    cr.rectangle(1.0, h - 3.0, (w - 2.0).max(2.0), 2.0);
                    let _ = cr.fill();
                } else {
                    let bar_h = ((h - 3.0) * ratio).max(2.0);
                    let y = (h - 1.0) - bar_h;
                    cr.set_source_rgba(0.306, 0.467, 0.808, 0.90); // #4E77CE
                    cr.rectangle(1.0, y, (w - 2.0).max(2.0), bar_h);
                    let _ = cr.fill();
                }
            });
            bars_box.append(&bar_area);
        }
        container.append(&bars_box);
    }

    let meta_row = gtk4::Box::new(Orientation::Horizontal, 8);
    let exp_text = expires_at
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| l10n.format(L10nKey::ExpiresPrefix, &[s.get(..10).unwrap_or(s)]))
        .unwrap_or_default();
    let exp_lbl = gtk4::Label::new(Some(&exp_text));
    exp_lbl.add_css_class("chaka-caption");
    exp_lbl.add_css_class("chaka-tabular");
    exp_lbl.set_halign(gtk4::Align::Start);
    exp_lbl.set_hexpand(true);
    meta_row.append(&exp_lbl);

    let peak_text = if peak > 0 {
        l10n.format(L10nKey::PeakPrefix, &[&ByteFormat::human(peak)])
    } else {
        l10n.text(L10nKey::NoUsageYet).to_string()
    };
    let peak_lbl = gtk4::Label::new(Some(&peak_text));
    peak_lbl.add_css_class("chaka-caption");
    peak_lbl.add_css_class("chaka-tabular");
    peak_lbl.set_halign(gtk4::Align::End);
    meta_row.append(&peak_lbl);
    container.append(&meta_row);

    container
}
