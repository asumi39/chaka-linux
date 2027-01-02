//! GTK4/Libadwaita GUI bootstrap, single-instance listener, tray bridge, and clean teardown.

mod announcement_window;
mod debug_console;
mod main_window;
mod settings_window;
mod state;
mod tailnet_window;
mod theme;
mod tray;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

use gtk4::glib;
use gtk4::prelude::*;
use libadwaita as adw;

use crate::daemon::DaemonManager;
use crate::identity;
use crate::platform;
use crate::prefs::AppPreferences;
use crate::protocol::SettingsTabId;
use state::{AppStore, UiEvent};
use tray::{TrayCommand, TrayController, TrayViewModel};

pub fn run(raw_args: Vec<String>) -> Result<(), String> {
    // Forward deep-links / --quit / raise requests to an existing primary instance before GTK init.
    if platform::forward_args_to_primary(&raw_args) {
        return Ok(());
    }

    let daemon_probe = DaemonManager::default_local();
    let prefs_probe = AppPreferences::load_default();
    let has_account = AppPreferences::has_persisted_account(daemon_probe.data_dir());
    let initial_silent = AppPreferences::should_start_silently(
        &raw_args,
        prefs_probe.is_silent_launch_enabled(has_account),
        has_account,
    );

    let app = adw::Application::builder()
        .application_id(identity::app_id())
        .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
        .build();

    let args_rc = Rc::new(RefCell::new(Some(raw_args)));
    app.connect_activate(move |app| {
        let Some(startup_args) = args_rc.borrow_mut().take() else {
            return;
        };

        adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceDark);
        theme::install_css();

        let (store, rx) = AppStore::new(initial_silent);
        let main_win = Rc::new(main_window::MainWindow::new(app, Rc::clone(&store)));
        let settings_win = Rc::new(settings_window::SettingsWindow::new(
            &main_win.window,
            Rc::clone(&store),
        ));
        let tailnet_win = Rc::new(tailnet_window::TailnetWindow::new(
            &main_win.window,
            Rc::clone(&store),
        ));
        let debug_win = Rc::new(debug_console::DebugConsoleWindow::new(
            &main_win.window,
            Rc::clone(&store),
        ));

        // StatusNotifierItem tray running on ksni's background thread, bridged via mpsc.
        let (tray_tx, tray_rx) = mpsc::channel::<TrayCommand>();
        let initial_vm = TrayViewModel {
            language: store.language(),
            locale: store.locale(),
            ..Default::default()
        };
        let tray = Rc::new(TrayController::spawn(initial_vm, move |cmd| {
            let _ = tray_tx.send(cmd);
        }));

        // Sync tray icon/menu whenever AppStore notifies.
        {
            let st = Rc::clone(&store);
            let tr = Rc::clone(&tray);
            store.add_listener(move || {
                let (connected, bound, tray_state, mode, active_line) = {
                    let d = st.data.borrow();
                    let active = d
                        .snapshot
                        .selected_node_item()
                        .map(|n| n.display_title().to_string())
                        .unwrap_or_else(|| d.snapshot.selected_node.clone());
                    (
                        d.snapshot.connected,
                        d.snapshot.account.bound,
                        d.snapshot.tray_state,
                        d.snapshot.mode,
                        active,
                    )
                };
                tr.update(TrayViewModel {
                    connected,
                    bound,
                    tray_state,
                    mode,
                    active_line,
                    language: st.language(),
                    locale: st.locale(),
                });
            });
        }

        // Single-instance listener forwards CLI / deep links into the GTK event pump.
        {
            let tx = store.tx.clone();
            platform::start_single_instance_listener(move |lines| {
                let _ = tx.send(UiEvent::ExternalArgs(lines));
            });
        }

        // Wire cross-window navigation & clean quit handler.
        {
            let mw = Rc::clone(&main_win);
            let sw = Rc::clone(&settings_win);
            let tw = Rc::clone(&tailnet_win);
            let dw = Rc::clone(&debug_win);
            let st_for_ann = Rc::clone(&store);
            let st_for_quit = Rc::clone(&store);
            let mw_for_ann = Rc::clone(&main_win);
            let tray_for_quit = Rc::clone(&tray);
            let dw_for_quit = Rc::clone(&debug_win);
            let app_for_quit = app.clone();
            let quitting_once = Rc::new(std::cell::Cell::new(false));

            store.set_window_actions(
                move || {
                    mw.window.set_visible(true);
                    mw.window.present();
                },
                move |tab: SettingsTabId| {
                    sw.show_tab(tab);
                },
                move || {
                    tw.window.present();
                },
                move |ann| {
                    announcement_window::present_announcement(
                        &mw_for_ann.window,
                        Rc::clone(&st_for_ann),
                        ann,
                    );
                },
                move || {
                    dw.open();
                },
                move || {
                    if quitting_once.replace(true) {
                        return;
                    }
                    st_for_quit.data.borrow_mut().is_quitting = true;
                    dw_for_quit.stop();
                    tray_for_quit.shutdown();
                    st_for_quit.daemon.shutdown_daemon_sync();
                    platform::cleanup_ui_socket();
                    app_for_quit.quit();
                },
            );
        }

        // Drain tray commands on the GTK main loop.
        {
            let st = Rc::clone(&store);
            glib::timeout_add_local(Duration::from_millis(40), move || {
                while let Ok(cmd) = tray_rx.try_recv() {
                    match cmd {
                        TrayCommand::OpenWindow => st.request_open_window(),
                        TrayCommand::OpenSettings => {
                            st.request_open_window();
                            st.request_open_settings(SettingsTabId::General);
                        }
                        TrayCommand::ToggleConnection => st.toggle_connection(),
                        TrayCommand::SetMode(m) => st.set_mode(m),
                        TrayCommand::RefreshUsage => st.refresh_account(),
                        TrayCommand::SetLanguage(lang) => st.set_language(lang),
                        TrayCommand::Quit => st.request_quit(),
                    }
                }
                glib::ControlFlow::Continue
            });
        }

        // Keep app alive when main window is hidden to tray; explicit Quit calls app.quit().
        let _hold = app.hold();
        let _keepalive = (
            Rc::clone(&main_win),
            Rc::clone(&settings_win),
            Rc::clone(&tailnet_win),
            Rc::clone(&debug_win),
            Rc::clone(&tray),
            _hold,
        );
        app.connect_shutdown(move |_| {
            let _ = &_keepalive;
        });

        store.start_event_pump(rx);
        store.start_polling();
        store.bootstrap();

        if !initial_silent {
            main_win.window.present();
        }

        let deep_links: Vec<String> = startup_args
            .into_iter()
            .filter(|a| a.starts_with("chaka://") || a.starts_with("asumi://"))
            .collect();
        if !deep_links.is_empty() {
            let _ = store.tx.send(UiEvent::ExternalArgs(deep_links));
        }
    });

    // Pass empty argv so GTK does not reject custom flags (--silent, --socket, chaka:// URIs).
    app.run_with_args::<&str>(&[]);
    Ok(())
}
