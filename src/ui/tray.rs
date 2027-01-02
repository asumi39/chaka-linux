//! StatusNotifierItem 3-state Linux system tray via ksni (blocking API).

use std::sync::{Arc, Mutex};

use ksni::blocking::TrayMethods;
use ksni::{Icon, MenuItem, Tray};

use crate::identity;
use crate::l10n::{AppLanguage, L10n, L10nKey, ResolvedLocale};
use crate::protocol::{ProxyMode, TrayState};

#[derive(Debug, Clone)]
pub enum TrayCommand {
    OpenWindow,
    OpenSettings,
    ToggleConnection,
    SetMode(ProxyMode),
    RefreshUsage,
    SetLanguage(AppLanguage),
    Quit,
}

#[derive(Debug, Clone)]
pub struct TrayViewModel {
    pub connected: bool,
    pub bound: bool,
    pub tray_state: TrayState,
    pub mode: ProxyMode,
    pub active_line: String,
    pub language: AppLanguage,
    pub locale: ResolvedLocale,
}

impl Default for TrayViewModel {
    fn default() -> Self {
        Self {
            connected: false,
            bound: false,
            tray_state: TrayState::Off,
            mode: ProxyMode::Rule,
            active_line: String::new(),
            language: AppLanguage::System,
            locale: ResolvedLocale::En,
        }
    }
}

struct ChakaTray {
    vm: Arc<Mutex<TrayViewModel>>,
    on_cmd: Arc<dyn Fn(TrayCommand) + Send + Sync>,
}

impl Tray for ChakaTray {
    fn id(&self) -> String {
        identity::app_id().to_string()
    }

    fn title(&self) -> String {
        "Chaka".to_string()
    }

    fn icon_name(&self) -> String {
        let state = self
            .vm
            .lock()
            .map(|v| v.tray_state)
            .unwrap_or(TrayState::Off);
        match state {
            TrayState::Off => "chaka-tray-off".to_string(),
            TrayState::Proxy => "chaka-tray-proxy".to_string(),
            TrayState::ProxyTailnet => "chaka-tray-tailnet".to_string(),
        }
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        let state = self
            .vm
            .lock()
            .map(|v| v.tray_state)
            .unwrap_or(TrayState::Off);
        vec![render_tray_icon(22, state), render_tray_icon(44, state)]
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        let vm = self.vm.lock().map(|v| v.clone()).unwrap_or_default();
        let l10n = L10n::new(vm.locale);
        let desc = if vm.connected {
            if vm.active_line.is_empty() {
                l10n.text(L10nKey::Connected).to_string()
            } else {
                format!("{} · {}", l10n.text(L10nKey::Connected), vm.active_line)
            }
        } else {
            l10n.text(L10nKey::Disconnected).to_string()
        };
        ksni::ToolTip {
            title: "Chaka".to_string(),
            description: desc,
            ..Default::default()
        }
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        (self.on_cmd)(TrayCommand::OpenWindow);
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        use ksni::menu::*;
        let vm = self.vm.lock().map(|v| v.clone()).unwrap_or_default();
        let l10n = L10n::new(vm.locale);

        let status_label = if !vm.bound {
            format!("Chaka · {}", l10n.text(L10nKey::SignedOut))
        } else if vm.connected {
            if vm.active_line.is_empty() {
                format!("● {}", l10n.text(L10nKey::Connected))
            } else {
                format!("● {} · {}", l10n.text(L10nKey::Connected), vm.active_line)
            }
        } else {
            format!("○ {}", l10n.text(L10nKey::Disconnected))
        };

        let toggle_label = if vm.connected {
            l10n.text(L10nKey::Disconnect)
        } else {
            l10n.text(L10nKey::Connect)
        };

        let lang_items: Vec<MenuItem<Self>> = AppLanguage::ALL
            .into_iter()
            .map(|lang| {
                CheckmarkItem {
                    label: lang.native_label(vm.locale).to_string(),
                    checked: vm.language == lang,
                    activate: Box::new(move |this: &mut Self| {
                        (this.on_cmd)(TrayCommand::SetLanguage(lang));
                    }),
                    ..Default::default()
                }
                .into()
            })
            .collect();

        vec![
            StandardItem {
                label: status_label,
                enabled: false,
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: toggle_label.to_string(),
                enabled: vm.bound,
                activate: Box::new(|this: &mut Self| {
                    (this.on_cmd)(TrayCommand::ToggleConnection);
                }),
                ..Default::default()
            }
            .into(),
            CheckmarkItem {
                label: l10n.text(L10nKey::MenuSmartMode).to_string(),
                enabled: vm.bound,
                checked: vm.mode == ProxyMode::Rule,
                activate: Box::new(|this: &mut Self| {
                    (this.on_cmd)(TrayCommand::SetMode(ProxyMode::Rule));
                }),
                ..Default::default()
            }
            .into(),
            CheckmarkItem {
                label: l10n.text(L10nKey::MenuGlobalMode).to_string(),
                enabled: vm.bound,
                checked: vm.mode == ProxyMode::Global,
                activate: Box::new(|this: &mut Self| {
                    (this.on_cmd)(TrayCommand::SetMode(ProxyMode::Global));
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: l10n.text(L10nKey::MenuRefreshUsage).to_string(),
                enabled: vm.bound,
                activate: Box::new(|this: &mut Self| {
                    (this.on_cmd)(TrayCommand::RefreshUsage);
                }),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: l10n.text(L10nKey::OpenMainWindow).to_string(),
                activate: Box::new(|this: &mut Self| {
                    (this.on_cmd)(TrayCommand::OpenWindow);
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: l10n.text(L10nKey::SettingsEllipsis).to_string(),
                activate: Box::new(|this: &mut Self| {
                    (this.on_cmd)(TrayCommand::OpenSettings);
                }),
                ..Default::default()
            }
            .into(),
            SubMenu {
                label: l10n.text(L10nKey::MenuLanguage).to_string(),
                submenu: lang_items,
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: l10n.text(L10nKey::QuitChaka).to_string(),
                activate: Box::new(|this: &mut Self| {
                    (this.on_cmd)(TrayCommand::Quit);
                }),
                ..Default::default()
            }
            .into(),
        ]
    }
}

pub struct TrayController {
    vm: Arc<Mutex<TrayViewModel>>,
    handle: Option<ksni::blocking::Handle<ChakaTray>>,
}

impl TrayController {
    pub fn spawn(
        initial: TrayViewModel,
        on_cmd: impl Fn(TrayCommand) + Send + Sync + 'static,
    ) -> Self {
        let vm = Arc::new(Mutex::new(initial));
        let tray = ChakaTray {
            vm: Arc::clone(&vm),
            on_cmd: Arc::new(on_cmd),
        };
        let handle = tray.spawn().ok();
        Self { vm, handle }
    }

    pub fn update(&self, next: TrayViewModel) {
        if let Ok(mut guard) = self.vm.lock() {
            *guard = next;
        }
        if let Some(h) = &self.handle {
            let _ = h.update(|_| {});
        }
    }

    pub fn shutdown(&self) {
        if let Some(h) = &self.handle {
            let _ = h.shutdown();
        }
    }
}

/// Generates an ARGB32 (network byte order per StatusNotifierItem spec) Chakana tray icon.
fn render_tray_icon(size: i32, state: TrayState) -> Icon {
    let mut data = vec![0u8; (size * size * 4) as usize];
    let s = size as f64;

    for y in 0..size {
        for x in 0..size {
            let nx = ((x as f64 + 0.5) / s) * 2.0 - 1.0;
            let ny = ((y as f64 + 0.5) / s) * 2.0 - 1.0;
            let ax = nx.abs();
            let ay = ny.abs();

            let inside_outer = (ax <= 0.30 && ay <= 0.85)
                || (ay <= 0.30 && ax <= 0.85)
                || (ax <= 0.58 && ay <= 0.58);
            let inside_hole = ax <= 0.27 && ay <= 0.27;
            let inside_ring = inside_outer && !inside_hole;
            let in_eye = (nx * nx + ny * ny).sqrt() <= 0.17;

            let pixel: [u8; 4] = match state {
                TrayState::Off => {
                    let inner_body = ((ax <= 0.19 && ay <= 0.74)
                        || (ay <= 0.19 && ax <= 0.74)
                        || (ax <= 0.47 && ay <= 0.47))
                        && !inside_hole;
                    if inside_ring && !inner_body {
                        [0xD8, 0x8C, 0x98, 0xB0]
                    } else {
                        [0, 0, 0, 0]
                    }
                }
                TrayState::Proxy => {
                    if inside_ring {
                        [0xFF, 0xF4, 0xF7, 0xFC]
                    } else {
                        [0, 0, 0, 0]
                    }
                }
                TrayState::ProxyTailnet => {
                    if inside_ring {
                        [0xFF, 0xF4, 0xF7, 0xFC]
                    } else if in_eye {
                        [0xFF, 0x41, 0xD1, 0xE0]
                    } else {
                        [0, 0, 0, 0]
                    }
                }
            };

            let idx = ((y * size + x) * 4) as usize;
            data[idx..idx + 4].copy_from_slice(&pixel);
        }
    }

    Icon {
        width: size,
        height: size,
        data,
    }
}
