//! Central observable UI state store bridging GTK main loop and background RPC threads.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use gtk4::glib;

use crate::daemon::DaemonManager;
use crate::identity;
use crate::ipc::DaemonClient;
use crate::l10n::{AppLanguage, L10n, ResolvedLocale};
use crate::logs::ClientLogBuffer;
use crate::platform;
use crate::prefs::AppPreferences;
use crate::protocol::{
    AddEmbeddedTailnetParams, AnnouncementInfo, CheckUpdateParams, DiagResult, LogEntry,
    LogsResult, ProxyMode, RuntimeStats, SettingsTabId, StartTailnetLoginParams, StateSnapshot,
    TailnetOptionsParams, TailnetProfile, TunnelMode, UpdateInfo, UpdateStatus, VersionInfo,
};
use crate::updater::{self, AppUpdatePhase, AppUpdateStage};

pub enum UiEvent {
    Bootstrapped(Result<(VersionInfo, StateSnapshot), String>),
    StateUpdated(Result<StateSnapshot, String>, bool /* clear_busy */),
    PolledState(Result<StateSnapshot, String>),
    DelaysUpdated(Result<StateSnapshot, String>),
    TailnetStarted(Result<TailnetProfile, String>),
    TailnetAdded(Result<TailnetProfile, String>),
    TailnetOpDone(Result<StateSnapshot, String>),
    DiagDone(Result<DiagResult, String>),
    UpdateChecked(Result<UpdateInfo, String>),
    UpdateProgress(f64),
    UpdateVerifying,
    UpdateStaged(Result<(String, std::path::PathBuf), String>),
    HelperOpDone(Result<(), String>),
    LogsTailed(Result<LogsResult, String>),
    LogsCleared(Result<(), String>),
    LogLevelSet(Result<String, String>),
    ExternalArgs(Vec<String>),
    Toast(String),
    ClearToast,
}

#[derive(Default)]
pub struct StoreData {
    pub snapshot: StateSnapshot,
    pub daemon_version: Option<VersionInfo>,
    pub is_bootstrapping: bool,
    pub bootstrap_error: Option<String>,
    pub is_busy: bool,
    pub is_pinging: bool,
    pub is_checking_update: bool,
    pub is_running_diag: bool,
    pub is_quitting: bool,
    pub inline_error: Option<String>,
    pub diag_result: Option<DiagResult>,
    pub update_phase: AppUpdatePhase,
    pub pending_tailnet_auth: Option<TailnetProfile>,
    pub pending_announcement: Option<AnnouncementInfo>,
    pub active_announcement_id: Option<String>,
    pub awaiting_initial_silent_suppression: bool,
    pub window_visible: bool,
    pub settings_open: bool,
    pub settings_tab: SettingsTabId,
    pub tailnet_modal_open: bool,
    pub tailnet_modal_error: Option<String>,
    pub debug_open: bool,
    pub debug_server_entries: Vec<LogEntry>,
    pub debug_next_seq: u64,
    pub debug_dropped: u64,
    pub debug_core_level: String,
    pub debug_stats: Option<RuntimeStats>,
    pub toast: Option<String>,
    pub post_sign_in_defaults_synced: bool,
    pub last_auto_update_check_unix: i64,
    pub auto_staged_version: Option<String>,
}

pub type NotifyCallback = Rc<dyn Fn()>;

pub struct AppStore {
    pub data: RefCell<StoreData>,
    pub prefs: RefCell<AppPreferences>,
    pub client: DaemonClient,
    pub daemon: Arc<DaemonManager>,
    pub client_logs: Arc<ClientLogBuffer>,
    pub tx: Sender<UiEvent>,
    listeners: RefCell<Vec<NotifyCallback>>,
    open_window_cb: RefCell<Option<Box<dyn Fn()>>>,
    open_settings_cb: RefCell<Option<Box<dyn Fn(SettingsTabId)>>>,
    open_tailnet_cb: RefCell<Option<Box<dyn Fn()>>>,
    open_announcement_cb: RefCell<Option<Box<dyn Fn(AnnouncementInfo)>>>,
    open_debug_cb: RefCell<Option<Box<dyn Fn()>>>,
    quit_cb: RefCell<Option<Box<dyn Fn()>>>,
}

impl AppStore {
    pub fn new(initial_silent: bool) -> (Rc<Self>, Receiver<UiEvent>) {
        let daemon = Arc::new(DaemonManager::default_local());
        let client = DaemonClient::new(daemon.socket_path());
        let client_logs = Arc::new(ClientLogBuffer::default());
        let prefs = AppPreferences::load_default();
        let (tx, rx) = mpsc::channel();

        let store = Rc::new(Self {
            data: RefCell::new(StoreData {
                is_bootstrapping: true,
                awaiting_initial_silent_suppression: initial_silent,
                window_visible: !initial_silent,
                debug_core_level: "warn".to_string(),
                ..Default::default()
            }),
            prefs: RefCell::new(prefs),
            client,
            daemon,
            client_logs,
            tx,
            listeners: RefCell::new(Vec::new()),
            open_window_cb: RefCell::new(None),
            open_settings_cb: RefCell::new(None),
            open_tailnet_cb: RefCell::new(None),
            open_announcement_cb: RefCell::new(None),
            open_debug_cb: RefCell::new(None),
            quit_cb: RefCell::new(None),
        });
        (store, rx)
    }

    pub fn add_listener<F: Fn() + 'static>(&self, cb: F) {
        self.listeners.borrow_mut().push(Rc::new(cb));
    }

    pub fn notify(&self) {
        let cbs: Vec<NotifyCallback> = self.listeners.borrow().clone();
        for cb in cbs {
            cb();
        }
    }

    pub fn set_window_actions(
        &self,
        open_window: impl Fn() + 'static,
        open_settings: impl Fn(SettingsTabId) + 'static,
        open_tailnet: impl Fn() + 'static,
        open_announcement: impl Fn(AnnouncementInfo) + 'static,
        open_debug: impl Fn() + 'static,
        quit: impl Fn() + 'static,
    ) {
        *self.open_window_cb.borrow_mut() = Some(Box::new(open_window));
        *self.open_settings_cb.borrow_mut() = Some(Box::new(open_settings));
        *self.open_tailnet_cb.borrow_mut() = Some(Box::new(open_tailnet));
        *self.open_announcement_cb.borrow_mut() = Some(Box::new(open_announcement));
        *self.open_debug_cb.borrow_mut() = Some(Box::new(open_debug));
        *self.quit_cb.borrow_mut() = Some(Box::new(quit));
    }

    pub fn request_open_window(&self) {
        self.data.borrow_mut().awaiting_initial_silent_suppression = false;
        self.data.borrow_mut().window_visible = true;
        if let Some(cb) = self.open_window_cb.borrow().as_ref() {
            cb();
        }
        self.maybe_present_announcement();
    }

    pub fn request_open_settings(&self, tab: SettingsTabId) {
        self.data.borrow_mut().settings_tab = tab;
        if let Some(cb) = self.open_settings_cb.borrow().as_ref() {
            cb(tab);
        }
    }

    pub fn request_open_tailnet(&self) {
        self.data.borrow_mut().tailnet_modal_error = None;
        if let Some(cb) = self.open_tailnet_cb.borrow().as_ref() {
            cb();
        }
    }

    pub fn request_open_debug(&self) {
        if let Some(cb) = self.open_debug_cb.borrow().as_ref() {
            cb();
        }
    }

    pub fn request_quit(&self) {
        if let Some(cb) = self.quit_cb.borrow().as_ref() {
            cb();
        }
    }

    pub fn language(&self) -> AppLanguage {
        self.prefs.borrow().get_language()
    }

    pub fn locale(&self) -> ResolvedLocale {
        self.language().resolve()
    }

    pub fn l10n(&self) -> L10n {
        L10n::new(self.locale())
    }

    pub fn set_language(&self, lang: AppLanguage) {
        self.prefs.borrow_mut().set_language(lang);
        self.log_info(format!("language set to {}", lang.to_wire()));
        self.notify();
    }

    pub fn log_info(&self, msg: impl AsRef<str>) {
        self.client_logs.append("info", msg);
    }

    pub fn log_warn(&self, msg: impl AsRef<str>) {
        self.client_logs.append("warn", msg);
    }

    pub fn log_error(&self, msg: impl AsRef<str>) {
        self.client_logs.append("error", msg);
    }

    pub fn show_toast(&self, text: String) {
        self.data.borrow_mut().toast = Some(text);
        self.notify();
        let tx = self.tx.clone();
        glib::timeout_add_local_once(Duration::from_secs(2), move || {
            let _ = tx.send(UiEvent::ClearToast);
        });
    }

    pub fn start_event_pump(self: &Rc<Self>, rx: Receiver<UiEvent>) {
        let store = Rc::clone(self);
        glib::timeout_add_local(Duration::from_millis(40), move || {
            let mut changed = false;
            while let Ok(evt) = rx.try_recv() {
                changed |= store.handle_event(evt);
            }
            if changed {
                store.notify();
            }
            glib::ControlFlow::Continue
        });
    }

    pub fn start_polling(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        let tick = Rc::new(RefCell::new(0u64));
        glib::timeout_add_local(Duration::from_millis(1500), move || {
            let Some(store) = weak.upgrade() else {
                return glib::ControlFlow::Break;
            };
            let mut t = tick.borrow_mut();
            *t += 1;
            let (waiting_auth, bootstrapping, quitting) = {
                let d = store.data.borrow();
                (
                    d.pending_tailnet_auth.is_some(),
                    d.is_bootstrapping,
                    d.is_quitting,
                )
            };
            if quitting || bootstrapping {
                return glib::ControlFlow::Continue;
            }
            // Poll every 1.5s while waiting on Tailscale OAuth, else every ~4.5s (3 ticks).
            if waiting_auth || (*t % 3 == 0) {
                store.poll_state();
            }
            glib::ControlFlow::Continue
        });
    }

    pub fn bootstrap(&self) {
        {
            let mut d = self.data.borrow_mut();
            d.is_bootstrapping = true;
            d.bootstrap_error = None;
        }
        self.log_info(format!(
            "bootstrapping Chaka Linux {} (app_id={})",
            identity::APP_VERSION,
            identity::app_id()
        ));
        self.notify();

        let daemon = Arc::clone(&self.daemon);
        let client = self.client.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = daemon
                .ensure_running(&client)
                .and_then(|ver| client.fetch_state().map(|st| (ver, st)));
            let _ = tx.send(UiEvent::Bootstrapped(res));
        });
    }

    pub fn poll_state(&self) {
        let client = self.client.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let _ = tx.send(UiEvent::PolledState(client.fetch_state()));
        });
    }

    pub fn toggle_connection(&self) {
        let connected = self.data.borrow().snapshot.connected;
        self.data.borrow_mut().is_busy = true;
        self.data.borrow_mut().inline_error = None;
        self.notify();

        let client = self.client.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = if connected {
                client.disconnect()
            } else {
                client.connect()
            };
            let _ = tx.send(UiEvent::StateUpdated(res, true));
        });
    }

    pub fn set_mode(&self, mode: ProxyMode) {
        self.data.borrow_mut().is_busy = true;
        self.data.borrow_mut().inline_error = None;
        self.notify();
        let client = self.client.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let _ = tx.send(UiEvent::StateUpdated(client.set_mode(Some(mode), None), true));
        });
    }

    pub fn set_tunnel_mode(&self, tunnel_mode: TunnelMode) {
        let needs_helper = tunnel_mode == TunnelMode::Tun && {
            let d = self.data.borrow();
            d.snapshot
                .helper
                .as_ref()
                .map(|h| !h.installed || h.needs_upgrade())
                .unwrap_or(!d.snapshot.tun_privileged)
        };
        if needs_helper {
            self.install_or_upgrade_helper(true);
            return;
        }
        self.data.borrow_mut().is_busy = true;
        self.data.borrow_mut().inline_error = None;
        self.notify();
        let client = self.client.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let _ = tx.send(UiEvent::StateUpdated(
                client.set_mode(None, Some(tunnel_mode)),
                true,
            ));
        });
    }

    pub fn install_or_upgrade_helper(&self, switch_to_tun_after: bool) {
        self.data.borrow_mut().is_busy = true;
        self.data.borrow_mut().inline_error = None;
        self.log_info("installing/upgrading chaka-kernel-helper systemd unit");
        self.notify();
        let daemon = Arc::clone(&self.daemon);
        let client = self.client.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = daemon.install_or_upgrade_helper();
            match res {
                Ok(()) => {
                    thread::sleep(Duration::from_millis(600));
                    if switch_to_tun_after {
                        let st = client.set_mode(None, Some(TunnelMode::Tun));
                        let _ = tx.send(UiEvent::StateUpdated(st, true));
                    } else {
                        let _ = tx.send(UiEvent::HelperOpDone(Ok(())));
                        let _ = tx.send(UiEvent::StateUpdated(client.fetch_state(), true));
                    }
                }
                Err(e) => {
                    let _ = tx.send(UiEvent::HelperOpDone(Err(e)));
                }
            }
        });
    }

    pub fn uninstall_helper(&self) {
        self.data.borrow_mut().is_busy = true;
        self.data.borrow_mut().inline_error = None;
        self.log_info("removing chaka-kernel-helper systemd unit");
        self.notify();
        let daemon = Arc::clone(&self.daemon);
        let client = self.client.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let _ = client.set_mode(None, Some(TunnelMode::SystemProxy));
            let res = daemon.uninstall_helper();
            let _ = tx.send(UiEvent::HelperOpDone(res));
            let _ = tx.send(UiEvent::StateUpdated(client.fetch_state(), true));
        });
    }

    pub fn bind_account(&self, raw: String) {
        let trimmed = raw.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        self.data.borrow_mut().is_busy = true;
        self.data.borrow_mut().inline_error = None;
        self.notify();
        let client = self.client.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let _ = tx.send(UiEvent::StateUpdated(client.bind_account(&trimmed), true));
        });
    }

    pub fn refresh_account(&self) {
        self.data.borrow_mut().is_busy = true;
        self.data.borrow_mut().inline_error = None;
        self.notify();
        let client = self.client.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let _ = tx.send(UiEvent::StateUpdated(client.refresh_account(), true));
        });
    }

    pub fn unbind_account(&self) {
        self.data.borrow_mut().is_busy = true;
        self.data.borrow_mut().inline_error = None;
        let _ = platform::sync_autostart(false);
        self.data.borrow_mut().post_sign_in_defaults_synced = false;
        self.notify();
        let client = self.client.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let _ = tx.send(UiEvent::StateUpdated(client.unbind_account(), true));
        });
    }

    pub fn select_node(&self, node: String) {
        self.data.borrow_mut().is_busy = true;
        self.data.borrow_mut().inline_error = None;
        self.notify();
        let client = self.client.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let _ = tx.send(UiEvent::StateUpdated(client.select_node(&node), true));
        });
    }

    pub fn test_delays(&self, nodes: Option<Vec<String>>) {
        self.data.borrow_mut().is_pinging = true;
        self.notify();
        let client = self.client.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = client
                .test_delays(None, nodes)
                .and_then(|_| client.fetch_state());
            let _ = tx.send(UiEvent::DelaysUpdated(res));
        });
    }

    pub fn switch_tailnet(&self, id: String) {
        self.data.borrow_mut().is_busy = true;
        self.data.borrow_mut().inline_error = None;
        self.notify();
        let client = self.client.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let _ = tx.send(UiEvent::TailnetOpDone(client.switch_tailnet(&id)));
        });
    }

    pub fn disconnect_tailnet(&self) {
        self.data.borrow_mut().is_busy = true;
        self.notify();
        let client = self.client.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let _ = tx.send(UiEvent::TailnetOpDone(client.disconnect_tailnet()));
        });
    }

    pub fn remove_tailnet(&self, id: String) {
        self.data.borrow_mut().is_busy = true;
        self.notify();
        let client = self.client.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = client.remove_tailnet(&id).and_then(|_| client.fetch_state());
            let _ = tx.send(UiEvent::TailnetOpDone(res));
        });
    }

    pub fn start_tailnet_oauth(&self, params: StartTailnetLoginParams) {
        self.data.borrow_mut().is_busy = true;
        self.data.borrow_mut().tailnet_modal_error = None;
        self.notify();
        let client = self.client.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let _ = tx.send(UiEvent::TailnetStarted(client.start_tailnet_login(params)));
        });
    }

    pub fn add_tailnet_advanced(&self, params: AddEmbeddedTailnetParams) {
        self.data.borrow_mut().is_busy = true;
        self.data.borrow_mut().tailnet_modal_error = None;
        self.notify();
        let client = self.client.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let _ = tx.send(UiEvent::TailnetAdded(client.add_embedded_tailnet(params)));
        });
    }

    pub fn cancel_tailnet_login(&self, id: String) {
        self.data.borrow_mut().pending_tailnet_auth = None;
        self.data.borrow_mut().is_busy = true;
        self.notify();
        let client = self.client.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let _ = tx.send(UiEvent::TailnetOpDone(client.cancel_tailnet_login(&id)));
        });
    }

    #[allow(dead_code)]
    pub fn set_tailnet_options(&self, params: TailnetOptionsParams) {
        let client = self.client.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = client
                .set_tailnet_options(params)
                .and_then(|_| client.fetch_state());
            let _ = tx.send(UiEvent::TailnetOpDone(res));
        });
    }

    pub fn run_diag(&self) {
        self.data.borrow_mut().is_running_diag = true;
        self.notify();
        let client = self.client.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let _ = tx.send(UiEvent::DiagDone(client.run_diag()));
        });
    }

    pub fn check_updates(&self, force: bool) {
        if self.data.borrow().is_checking_update {
            return;
        }
        self.data.borrow_mut().is_checking_update = true;
        self.notify();
        let client = self.client.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = client.check_update(CheckUpdateParams {
                current_version: Some(identity::APP_VERSION.to_string()),
                platform: Some(identity::platform_token().to_string()),
                force,
            });
            let _ = tx.send(UiEvent::UpdateChecked(res));
        });
    }

    pub fn set_auto_check_updates(&self, enabled: bool) {
        let client = self.client.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let _ = tx.send(UiEvent::UpdateChecked(client.set_update_config(enabled)));
        });
    }

    pub fn set_auto_install_updates(&self, enabled: bool) {
        {
            let mut prefs = self.prefs.borrow_mut();
            prefs.data.auto_install_updates = enabled;
            let _ = prefs.save();
        }
        self.notify();
    }

    pub fn set_launch_at_login(&self, enabled: bool) {
        let bound = self.data.borrow().snapshot.account.bound;
        {
            let mut prefs = self.prefs.borrow_mut();
            prefs.data.launch_at_login = Some(enabled);
            let _ = prefs.save();
        }
        let res = platform::sync_autostart(enabled && bound);
        if let Err(err) = res {
            self.log_error(format!("autostart sync failed: {err}"));
            self.data.borrow_mut().inline_error = Some(err);
        }
        self.notify();
    }

    pub fn set_silent_launch(&self, enabled: bool) {
        {
            let mut prefs = self.prefs.borrow_mut();
            prefs.data.silent_launch = Some(enabled);
            let _ = prefs.save();
        }
        self.notify();
    }

    pub fn dismiss_update(&self, version: String) {
        {
            let mut prefs = self.prefs.borrow_mut();
            prefs.data.dismissed_update_version = Some(version);
            let _ = prefs.save();
        }
        self.notify();
    }

    pub fn start_update_download(&self, info: UpdateInfo, require_sha256: bool) {
        if self.data.borrow().update_phase.is_transferring() {
            return;
        }
        let version = info.latest_version.clone().unwrap_or_default();
        {
            let mut d = self.data.borrow_mut();
            d.update_phase = AppUpdatePhase {
                stage: AppUpdateStage::Downloading,
                progress: 0.0,
                version: Some(version.clone()),
                staged_dir: None,
                error: None,
            };
        }
        self.log_info(format!("downloading update {version}"));
        self.notify();

        let use_proxy = self.data.borrow().snapshot.connected
            && self.data.borrow().snapshot.tunnel_mode == TunnelMode::SystemProxy;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let tx_p = tx.clone();
            let tx_v = tx.clone();
            let res = updater::download_and_stage(
                &info,
                use_proxy,
                require_sha256,
                move |p| {
                    let _ = tx_p.send(UiEvent::UpdateProgress(p));
                },
                move || {
                    let _ = tx_v.send(UiEvent::UpdateVerifying);
                },
            );
            let _ = tx.send(UiEvent::UpdateStaged(res.map(|dir| (version, dir))));
        });
    }

    pub fn apply_staged_update(&self) {
        let staged = self.data.borrow().update_phase.staged_dir.clone();
        let Some(dir) = staged else { return };
        let daemon = Arc::clone(&self.daemon);
        let res = updater::apply_staged_and_relaunch(&dir, || {
            daemon.shutdown_daemon_sync();
            platform::cleanup_ui_socket();
        });
        match res {
            Ok(()) => {
                self.data.borrow_mut().is_quitting = true;
                self.request_quit();
            }
            Err(e) => {
                self.log_error(format!("apply update failed: {e}"));
                let mut d = self.data.borrow_mut();
                d.update_phase.stage = AppUpdateStage::Failed;
                d.update_phase.error = Some(e);
                drop(d);
                self.notify();
            }
        }
    }

    pub fn dismiss_announcement(&self, id: &str) {
        if !id.is_empty() {
            self.prefs.borrow_mut().mark_announcement_dismissed(id);
        }
        let mut d = self.data.borrow_mut();
        if d.active_announcement_id.as_deref() == Some(id) {
            d.active_announcement_id = None;
        }
        if d.pending_announcement.as_ref().map(|a| a.id.as_str()) == Some(id) {
            d.pending_announcement = None;
        }
    }

    pub fn handle_deep_link(&self, raw: &str) {
        let trimmed = raw.trim();
        if !(trimmed.starts_with("chaka://") || trimmed.starts_with("asumi://")) {
            return;
        }
        self.log_info("received deep link activation");
        if trimmed.contains("/auth") || trimmed.contains("/bind") || trimmed.contains("token=") || trimmed.contains("sub=") {
            // Forward raw URI to daemon account.bind if it carries a link/code, otherwise raise window.
            self.bind_account(trimmed.to_string());
        }
        self.request_open_window();
    }

    pub fn tail_logs(&self, after_seq: Option<u64>, limit: i32) {
        let client = self.client.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let _ = tx.send(UiEvent::LogsTailed(client.tail_logs(
                after_seq,
                Some(limit),
                None,
                None,
            )));
        });
    }

    pub fn clear_all_logs(&self) {
        self.client_logs.clear();
        {
            let mut d = self.data.borrow_mut();
            d.debug_server_entries.clear();
            d.debug_dropped = 0;
        }
        self.notify();
        let client = self.client.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let _ = tx.send(UiEvent::LogsCleared(client.clear_logs().map(|_| ())));
        });
    }

    pub fn set_core_log_level(&self, level: String) {
        let client = self.client.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let _ = tx.send(UiEvent::LogLevelSet(
                client.set_log_level(&level).map(|r| r.log_level),
            ));
        });
    }

    pub fn reset_core_log_level_silent(&self) {
        let cur = self.data.borrow().debug_core_level.clone();
        if cur != "warn" {
            self.data.borrow_mut().debug_core_level = "warn".to_string();
            let client = self.client.clone();
            thread::spawn(move || {
                let _ = client.set_log_level("warn");
            });
        }
    }

    pub fn clear_error(&self) {
        self.data.borrow_mut().inline_error = None;
        self.notify();
    }

    fn apply_snapshot(&self, snap: StateSnapshot) -> bool {
        let mut changed = false;
        let mut newly_bound = false;
        let mut auth_finished = false;
        let mut candidate_announcement: Option<AnnouncementInfo> = None;
        let mut trigger_auto_update_info: Option<UpdateInfo> = None;

        {
            let mut d = self.data.borrow_mut();
            if !d.snapshot.is_semantically_equal(&snap) {
                changed = true;
            }
            if snap.account.bound && !d.post_sign_in_defaults_synced {
                d.post_sign_in_defaults_synced = true;
                newly_bound = true;
            }
            if let Some(pending) = d.pending_tailnet_auth.clone() {
                if let Some(hit) = snap.tailnets.iter().find(|t| t.id == pending.id) {
                    let st = hit.status.as_deref().unwrap_or("");
                    if st == "connected" || (hit.ips.as_ref().map(|v| !v.is_empty()).unwrap_or(false)) {
                        d.pending_tailnet_auth = None;
                        auth_finished = true;
                        changed = true;
                    } else if let Some(err) = hit.error.as_deref().filter(|e| !e.is_empty()) {
                        d.tailnet_modal_error = Some(err.to_string());
                        d.pending_tailnet_auth = None;
                        changed = true;
                    } else {
                        d.pending_tailnet_auth = Some(hit.clone());
                    }
                }
            }
            if let Some(ann) = snap.announcement.clone() {
                if ann.valid_url().is_some() && !ann.is_expired() {
                    let dismissed = self
                        .prefs
                        .borrow()
                        .data
                        .dismissed_announcements
                        .iter()
                        .any(|id| id == &ann.id);
                    if !dismissed && d.active_announcement_id.as_deref() != Some(&ann.id) {
                        d.pending_announcement = Some(ann.clone());
                        candidate_announcement = Some(ann);
                    }
                }
            }
            if let Some(up) = snap.update.clone() {
                if up.status == UpdateStatus::UpdateAvailable
                    && self.prefs.borrow().data.auto_install_updates
                    && updater::can_auto_stage(&up)
                    && updater::install_dir_is_writable()
                    && d.auto_staged_version != up.latest_version
                    && d.update_phase.stage == AppUpdateStage::Idle
                {
                    d.auto_staged_version = up.latest_version.clone();
                    trigger_auto_update_info = Some(up);
                }
            }
            d.snapshot = snap;
        }

        if newly_bound {
            let mut prefs = self.prefs.borrow_mut();
            let _ = prefs.enable_post_sign_in_defaults_if_unset(true);
            let enable_login = prefs.is_launch_at_login_enabled(true);
            drop(prefs);
            let _ = platform::sync_autostart(enable_login);
            platform::register_uri_schemes();
            self.log_info("applied post-sign-in defaults and URI handlers");
        }
        if auth_finished {
            self.log_info("Tailscale OAuth sign-in completed");
        }
        if candidate_announcement.is_some() {
            self.maybe_present_announcement();
        }
        if let Some(up) = trigger_auto_update_info {
            self.start_update_download(up, true);
        }
        changed
    }

    fn maybe_present_announcement(&self) {
        let ann = {
            let mut d = self.data.borrow_mut();
            if d.awaiting_initial_silent_suppression || !d.window_visible {
                return;
            }
            if d.active_announcement_id.is_some() {
                return;
            }
            let Some(next) = d.pending_announcement.clone() else {
                return;
            };
            d.active_announcement_id = Some(next.id.clone());
            next
        };
        if let Some(cb) = self.open_announcement_cb.borrow().as_ref() {
            cb(ann);
        }
    }

    fn handle_event(&self, evt: UiEvent) -> bool {
        match evt {
            UiEvent::Bootstrapped(res) => {
                let mut d = self.data.borrow_mut();
                d.is_bootstrapping = false;
                drop(d);
                match res {
                    Ok((ver, snap)) => {
                        self.log_info(format!(
                            "connected to chaka-daemon {} (protocol {})",
                            ver.core_version, ver.protocol_version
                        ));
                        self.data.borrow_mut().daemon_version = Some(ver);
                        self.data.borrow_mut().bootstrap_error = None;
                        self.apply_snapshot(snap);
                        self.check_updates(false);
                    }
                    Err(err) => {
                        self.log_error(format!("bootstrap failed: {err}"));
                        self.data.borrow_mut().bootstrap_error = Some(err);
                    }
                }
                true
            }
            UiEvent::StateUpdated(res, clear_busy) => {
                if clear_busy {
                    self.data.borrow_mut().is_busy = false;
                }
                match res {
                    Ok(snap) => {
                        self.data.borrow_mut().inline_error = None;
                        self.apply_snapshot(snap);
                    }
                    Err(err) => {
                        self.log_error(format!("rpc error: {err}"));
                        self.data.borrow_mut().inline_error = Some(err);
                    }
                }
                true
            }
            UiEvent::PolledState(res) => match res {
                Ok(snap) => self.apply_snapshot(snap),
                Err(_) => false,
            },
            UiEvent::DelaysUpdated(res) => {
                self.data.borrow_mut().is_pinging = false;
                match res {
                    Ok(snap) => {
                        self.apply_snapshot(snap);
                    }
                    Err(err) => {
                        self.log_warn(format!("delay probe failed: {err}"));
                        self.data.borrow_mut().inline_error = Some(err);
                    }
                }
                true
            }
            UiEvent::TailnetStarted(res) => {
                self.data.borrow_mut().is_busy = false;
                match res {
                    Ok(profile) => {
                        if let Some(url) = profile.auth_url.as_deref() {
                            platform::open_external_https(url);
                        }
                        self.data.borrow_mut().pending_tailnet_auth = Some(profile);
                        self.log_info("started Tailscale OAuth browser flow");
                    }
                    Err(err) => {
                        self.log_error(format!("tailnet OAuth start failed: {err}"));
                        self.data.borrow_mut().tailnet_modal_error = Some(err);
                    }
                }
                true
            }
            UiEvent::TailnetAdded(res) => {
                self.data.borrow_mut().is_busy = false;
                match res {
                    Ok(profile) => {
                        if profile.auth_url.is_some() {
                            if let Some(url) = profile.auth_url.as_deref() {
                                platform::open_external_https(url);
                            }
                            self.data.borrow_mut().pending_tailnet_auth = Some(profile);
                        } else {
                            self.poll_state();
                        }
                    }
                    Err(err) => {
                        self.log_error(format!("tailnet add failed: {err}"));
                        self.data.borrow_mut().tailnet_modal_error = Some(err);
                    }
                }
                true
            }
            UiEvent::TailnetOpDone(res) => {
                self.data.borrow_mut().is_busy = false;
                match res {
                    Ok(snap) => {
                        self.apply_snapshot(snap);
                    }
                    Err(err) => {
                        self.log_error(format!("tailnet op failed: {err}"));
                        self.data.borrow_mut().inline_error = Some(err);
                    }
                }
                true
            }
            UiEvent::DiagDone(res) => {
                self.data.borrow_mut().is_running_diag = false;
                match res {
                    Ok(r) => self.data.borrow_mut().diag_result = Some(r),
                    Err(err) => {
                        self.log_warn(format!("connection check failed: {err}"));
                        self.data.borrow_mut().diag_result = Some(DiagResult {
                            ok: false,
                            error_message: Some(err),
                            ..Default::default()
                        });
                    }
                }
                true
            }
            UiEvent::UpdateChecked(res) => {
                self.data.borrow_mut().is_checking_update = false;
                match res {
                    Ok(info) => {
                        let should_stage = info.status == UpdateStatus::UpdateAvailable
                            && self.prefs.borrow().data.auto_install_updates
                            && updater::can_auto_stage(&info)
                            && updater::install_dir_is_writable()
                            && self.data.borrow().auto_staged_version != info.latest_version
                            && self.data.borrow().update_phase.stage == AppUpdateStage::Idle;
                        let clone_for_stage = if should_stage {
                            self.data.borrow_mut().auto_staged_version = info.latest_version.clone();
                            Some(info.clone())
                        } else {
                            None
                        };
                        self.data.borrow_mut().snapshot.update = Some(info);
                        if let Some(up) = clone_for_stage {
                            self.start_update_download(up, true);
                        }
                    }
                    Err(err) => self.log_warn(format!("update check failed: {err}")),
                }
                true
            }
            UiEvent::UpdateProgress(p) => {
                let mut d = self.data.borrow_mut();
                d.update_phase.stage = AppUpdateStage::Downloading;
                d.update_phase.progress = p;
                true
            }
            UiEvent::UpdateVerifying => {
                self.data.borrow_mut().update_phase.stage = AppUpdateStage::Verifying;
                true
            }
            UiEvent::UpdateStaged(res) => {
                match res {
                    Ok((ver, dir)) => {
                        self.log_info(format!("update {ver} verified and staged"));
                        self.data.borrow_mut().update_phase = AppUpdatePhase {
                            stage: AppUpdateStage::ReadyToRestart,
                            progress: 1.0,
                            version: Some(ver),
                            staged_dir: Some(dir),
                            error: None,
                        };
                    }
                    Err(err) => {
                        self.log_error(format!("update download failed: {err}"));
                        let mut d = self.data.borrow_mut();
                        d.update_phase.stage = AppUpdateStage::Failed;
                        d.update_phase.error = Some(err);
                    }
                }
                true
            }
            UiEvent::HelperOpDone(res) => {
                self.data.borrow_mut().is_busy = false;
                if let Err(err) = res {
                    self.log_error(format!("helper op failed: {err}"));
                    self.data.borrow_mut().inline_error = Some(err);
                }
                true
            }
            UiEvent::LogsTailed(res) => match res {
                Ok(payload) => {
                    let mut d = self.data.borrow_mut();
                    if payload.next_seq > d.debug_next_seq {
                        d.debug_next_seq = payload.next_seq;
                    }
                    if let Some(dropped) = payload.dropped {
                        d.debug_dropped = dropped;
                    }
                    if !payload.log_level.is_empty() {
                        d.debug_core_level = payload.log_level;
                    }
                    if payload.stats.is_some() {
                        d.debug_stats = payload.stats;
                    }
                    for entry in payload.entries {
                        if !d.debug_server_entries.iter().any(|e| e.seq == entry.seq) {
                            d.debug_server_entries.push(entry);
                        }
                    }
                    if d.debug_server_entries.len() > 1500 {
                        let excess = d.debug_server_entries.len() - 1500;
                        d.debug_server_entries.drain(0..excess);
                    }
                    true
                }
                Err(_) => false,
            },
            UiEvent::LogsCleared(_) => true,
            UiEvent::LogLevelSet(res) => match res {
                Ok(level) => {
                    self.data.borrow_mut().debug_core_level = level;
                    true
                }
                Err(err) => {
                    self.log_warn(format!("set core log level failed: {err}"));
                    false
                }
            },
            UiEvent::ExternalArgs(args) => {
                let mut handled = false;
                for arg in args {
                    if arg == "--quit" {
                        self.data.borrow_mut().is_quitting = true;
                        self.request_quit();
                        return false;
                    } else if arg.starts_with("chaka://") || arg.starts_with("asumi://") {
                        self.handle_deep_link(&arg);
                        handled = true;
                    } else if arg == "__raise__" {
                        self.request_open_window();
                        handled = true;
                    }
                }
                if !handled {
                    self.request_open_window();
                }
                true
            }
            UiEvent::Toast(msg) => {
                self.data.borrow_mut().toast = Some(msg);
                true
            }
            UiEvent::ClearToast => {
                self.data.borrow_mut().toast = None;
                true
            }
        }
    }
}
