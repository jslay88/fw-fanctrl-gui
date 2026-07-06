//! Tray icon with strategy radio menu, pause/resume, open, and quit.
//!
//! The menu is rebuilt from telemetry snapshots; a signature string avoids
//! rebuilding when nothing user-visible changed.

use std::sync::{Arc, Mutex};

use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{TrayIcon, TrayIconBuilder};
use tauri::{AppHandle, Emitter, Manager};

use crate::core::AppCore;
use crate::models::{ProbeStatus, TelemetrySnapshot};

const TRAY_ID: &str = "fw-fanctrl-tray";
const STRATEGY_PREFIX: &str = "strategy:";

/// Managed handle to the tray plus the signature of its current menu.
struct TrayState {
    tray: TrayIcon,
    signature: Mutex<String>,
}

/// Creates the tray icon during app setup.
pub fn init(app: &AppHandle) {
    let Ok(menu) = build_placeholder_menu(app) else {
        return;
    };

    let tray = TrayIconBuilder::with_id(TRAY_ID)
        .icon(tray_icon())
        .tooltip("Framework Fan Control")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| handle_menu_event(app, event.id.as_ref()))
        .build(app);

    if let Ok(tray) = tray {
        app.manage(TrayState {
            tray,
            signature: Mutex::new(String::new()),
        });
    }
}

/// Syncs the tray menu and tooltip with the latest telemetry snapshot.
pub fn sync(app: &AppHandle, snapshot: &TelemetrySnapshot) {
    let Some(state) = app.try_state::<TrayState>() else {
        return;
    };

    let signature = snapshot_signature(snapshot);
    {
        let mut current = state.signature.lock().unwrap();
        if *current == signature {
            return;
        }
        current.clone_from(&signature);
    }

    if let Ok(menu) = build_menu(app, snapshot) {
        let _ = state.tray.set_menu(Some(menu));
    }
    let _ = state.tray.set_tooltip(Some(tooltip(snapshot)));
}

fn tray_icon() -> tauri::image::Image<'static> {
    tauri::image::Image::from_bytes(include_bytes!("../icons/tray/tray-icon-64.png"))
        .expect("embedded tray icon must be valid PNG")
}

/// Signature of everything user-visible in the menu.
fn snapshot_signature(snapshot: &TelemetrySnapshot) -> String {
    match &snapshot.state {
        Some(state) => {
            let strategies: Vec<&str> = state
                .configuration
                .data
                .strategies
                .keys()
                .map(String::as_str)
                .collect();
            format!(
                "ok|{}|{}|{}|{}",
                state.strategy,
                state.is_default,
                state.active,
                strategies.join(",")
            )
        }
        None => format!("err|{:?}", snapshot.probe),
    }
}

fn tooltip(snapshot: &TelemetrySnapshot) -> String {
    match &snapshot.state {
        Some(state) if !state.active => "Framework Fan Control: paused".to_owned(),
        Some(state) => format!("Framework Fan Control: {}", state.strategy),
        None => match snapshot.probe {
            ProbeStatus::NotInstalled => "fw-fanctrl is not installed".to_owned(),
            ProbeStatus::Unsupported => "fw-fanctrl version unsupported".to_owned(),
            _ => "fw-fanctrl service unavailable".to_owned(),
        },
    }
}

fn build_placeholder_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let open = MenuItem::with_id(
        app,
        "open",
        "Open Framework Fan Control",
        true,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    Menu::with_items(app, &[&open, &PredefinedMenuItem::separator(app)?, &quit])
}

fn build_menu(app: &AppHandle, snapshot: &TelemetrySnapshot) -> tauri::Result<Menu<tauri::Wry>> {
    let menu = Menu::new(app)?;
    menu.append(&MenuItem::with_id(
        app,
        "open",
        "Open Framework Fan Control",
        true,
        None::<&str>,
    )?)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;

    match &snapshot.state {
        Some(state) => {
            for name in state.configuration.data.strategies.keys() {
                let checked = state.active && *name == state.strategy;
                menu.append(&CheckMenuItem::with_id(
                    app,
                    format!("{STRATEGY_PREFIX}{name}"),
                    name,
                    true,
                    checked,
                    None::<&str>,
                )?)?;
            }
            menu.append(&PredefinedMenuItem::separator(app)?)?;
            menu.append(&MenuItem::with_id(
                app,
                "reset",
                "Reset to default",
                !state.is_default,
                None::<&str>,
            )?)?;
            let (id, label) = if state.active {
                ("pause", "Pause fan control")
            } else {
                ("resume", "Resume fan control")
            };
            menu.append(&MenuItem::with_id(app, id, label, true, None::<&str>)?)?;
        }
        None => {
            menu.append(&MenuItem::with_id(
                app,
                "status",
                tooltip(snapshot),
                false,
                None::<&str>,
            )?)?;
        }
    }

    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?)?;
    Ok(menu)
}

fn handle_menu_event(app: &AppHandle, id: &str) {
    match id {
        "open" => crate::show_main_window(app),
        "quit" => app.exit(0),
        "reset" | "pause" | "resume" => run_core_action(app, id.to_owned(), None),
        _ => {
            if let Some(name) = id.strip_prefix(STRATEGY_PREFIX) {
                run_core_action(app, "use".to_owned(), Some(name.to_owned()));
            }
        }
    }
}

/// Runs a fanctrl action off the main thread and refreshes the tray after.
fn run_core_action(app: &AppHandle, action: String, argument: Option<String>) {
    let app = app.clone();
    std::thread::spawn(move || {
        let core = app.state::<Arc<AppCore>>();
        let result = match (action.as_str(), argument.as_deref()) {
            ("use", Some(name)) => core.set_strategy(name),
            ("reset", _) => core.reset_strategy(),
            ("pause", _) => core.pause(),
            ("resume", _) => core.resume(),
            _ => Ok(()),
        };

        if result.is_ok() {
            // Push the updated state immediately instead of waiting a poll cycle.
            let snapshot = core.telemetry();
            let _ = app.emit(crate::state::TELEMETRY_EVENT, &snapshot);
            sync(&app, &snapshot);
        }
    });
}
