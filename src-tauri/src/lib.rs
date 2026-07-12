//! Tauri application for fw-fanctrl-gui.
//!
//! The app runs fully unprivileged: fan control goes through the fw-fanctrl
//! command socket (the root service writes its own config), and systemd unit
//! operations rely on systemctl's native polkit integration.

mod backup;
mod commands;
mod config;
mod core;
mod fanctrl;
mod hwmon;
mod models;
mod power;
mod state;
mod systemd;
mod tray;

use std::sync::Arc;

use tauri::Manager;

use crate::backup::BackupStore;
use crate::core::AppCore;
use crate::fanctrl::CliFanctrlClient;
use crate::hwmon::SysfsHwmonReader;
use crate::power::SysfsPowerReader;
use crate::state::PollInterval;
use crate::systemd::SystemctlClient;

/// Resolves the fw-fanctrl CLI outside the `AppImage` `PATH` prefix.
fn resolve_fw_fanctrl_binary() -> String {
    for candidate in ["/usr/bin/fw-fanctrl", "/usr/local/bin/fw-fanctrl"] {
        if std::path::Path::new(candidate).is_file() {
            return candidate.to_owned();
        }
    }
    "fw-fanctrl".to_owned()
}

/// Builds and runs the Tauri application.
pub fn run() {
    let core = Arc::new(AppCore::new(
        Arc::new(CliFanctrlClient::new(resolve_fw_fanctrl_binary())),
        Arc::new(SystemctlClient),
        Arc::new(SysfsHwmonReader::default()),
        Arc::new(SysfsPowerReader::default()),
        BackupStore::default_location(),
    ));
    let interval = Arc::new(PollInterval::new());
    let poller_core = Arc::clone(&core);
    let poller_interval = Arc::clone(&interval);

    tauri::Builder::default()
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main_window(app);
        }))
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(core)
        .manage(interval)
        .setup(move |app| {
            tray::init(app.handle());
            state::spawn_poller(app.handle().clone(), poller_core, poller_interval);
            // Wayland workaround: title bar buttons are unresponsive after a
            // window starts hidden or is hidden and re-shown (close-to-tray
            // does this constantly). Toggling resizable on focus restores
            // them. https://github.com/tauri-apps/tauri/issues/11856
            if let Some(window) = app.get_webview_window("main") {
                let handle = window.clone();
                window.on_window_event(move |event| {
                    if matches!(event, tauri::WindowEvent::Focused(true)) {
                        let _ = handle.set_resizable(false);
                        let _ = handle.set_resizable(true);
                    }
                });
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // Close-to-tray: hide the window instead of exiting.
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let _ = window.hide();
                api.prevent_close();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::get_telemetry,
            commands::probe,
            commands::set_strategy,
            commands::reset_strategy,
            commands::pause,
            commands::resume,
            commands::apply_config,
            commands::list_backups,
            commands::restore_backup,
            commands::get_fan_rpms,
            commands::service_status,
            commands::service_action,
            commands::set_poll_interval,
            commands::set_charging_strategy,
            commands::set_charged_threshold,
            commands::save_json_file,
            commands::open_json_file,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

/// Shows and focuses the main window (tray "Open" and second-instance launches).
pub(crate) fn show_main_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}
