//! Tray icon with strategy switching, pause/resume, and open/quit.

use tauri::AppHandle;

use crate::models::TelemetrySnapshot;

/// Creates the tray icon during app setup. Implemented with the tray feature.
pub fn init(_app: &AppHandle) {}

/// Syncs the tray menu with the latest telemetry snapshot.
pub fn sync(_app: &AppHandle, _snapshot: &TelemetrySnapshot) {}
