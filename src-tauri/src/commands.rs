//! Thin Tauri IPC layer; every command delegates to [`AppCore`].

// Tauri commands must take `State` and deserialized args by value.
#![allow(clippy::needless_pass_by_value)]

use std::sync::Arc;

use tauri::State;

use crate::core::{AppCore, CoreError};
use crate::models::{
    BackupEntry, FanctrlConfig, FanctrlState, ProbeStatus, ServiceStatus, TelemetrySnapshot,
};
use crate::state::PollInterval;
use crate::systemd::UnitAction;

#[tauri::command]
pub fn get_state(core: State<'_, Arc<AppCore>>) -> Result<FanctrlState, CoreError> {
    core.state()
}

#[tauri::command]
pub fn get_telemetry(core: State<'_, Arc<AppCore>>) -> TelemetrySnapshot {
    core.telemetry()
}

#[tauri::command]
pub fn probe(core: State<'_, Arc<AppCore>>) -> ProbeStatus {
    core.probe()
}

#[tauri::command]
pub fn set_strategy(core: State<'_, Arc<AppCore>>, name: String) -> Result<(), CoreError> {
    core.set_strategy(&name)
}

#[tauri::command]
pub fn reset_strategy(core: State<'_, Arc<AppCore>>) -> Result<(), CoreError> {
    core.reset_strategy()
}

#[tauri::command]
pub fn pause(core: State<'_, Arc<AppCore>>) -> Result<(), CoreError> {
    core.pause()
}

#[tauri::command]
pub fn resume(core: State<'_, Arc<AppCore>>) -> Result<(), CoreError> {
    core.resume()
}

#[tauri::command]
pub fn apply_config(core: State<'_, Arc<AppCore>>, config: FanctrlConfig) -> Result<(), CoreError> {
    core.apply_config(&config)
}

#[tauri::command]
pub fn list_backups(core: State<'_, Arc<AppCore>>) -> Result<Vec<BackupEntry>, CoreError> {
    core.list_backups()
}

#[tauri::command]
pub fn restore_backup(core: State<'_, Arc<AppCore>>, name: String) -> Result<(), CoreError> {
    core.restore_backup(&name)
}

#[tauri::command]
pub fn get_fan_rpms(core: State<'_, Arc<AppCore>>) -> Vec<u32> {
    core.fan_rpms()
}

#[tauri::command]
pub fn service_status(core: State<'_, Arc<AppCore>>) -> Result<ServiceStatus, CoreError> {
    core.service_status()
}

#[tauri::command]
pub fn service_action(core: State<'_, Arc<AppCore>>, action: UnitAction) -> Result<(), CoreError> {
    core.service_action(action)
}

#[tauri::command]
pub fn set_poll_interval(interval: State<'_, Arc<PollInterval>>, ms: u64) {
    interval.set(ms);
}

#[tauri::command]
pub fn set_charging_strategy(
    core: State<'_, Arc<AppCore>>,
    name: Option<String>,
) -> Result<(), CoreError> {
    core.set_charging_strategy(name.as_deref())
}

#[tauri::command]
pub fn set_charged_threshold(
    core: State<'_, Arc<AppCore>>,
    percent: Option<u8>,
) -> Result<(), CoreError> {
    core.set_charged_threshold(percent)
}

/// Prompts for a save location and writes `contents`; `false` when canceled.
///
/// Async so the blocking native dialog runs off the main thread.
#[tauri::command]
pub async fn save_json_file(
    app: tauri::AppHandle,
    suggested_name: String,
    contents: String,
) -> Result<bool, String> {
    use tauri_plugin_dialog::DialogExt;

    tauri::async_runtime::spawn_blocking(move || {
        let Some(path) = app
            .dialog()
            .file()
            .add_filter("JSON", &["json"])
            .set_file_name(&suggested_name)
            .blocking_save_file()
        else {
            return Ok(false);
        };
        let path = path.into_path().map_err(|e| e.to_string())?;
        std::fs::write(path, contents).map_err(|e| e.to_string())?;
        Ok(true)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Prompts for a JSON file and returns its contents; `None` when canceled.
#[tauri::command]
pub async fn open_json_file(app: tauri::AppHandle) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;

    tauri::async_runtime::spawn_blocking(move || {
        let Some(path) = app
            .dialog()
            .file()
            .add_filter("JSON", &["json"])
            .blocking_pick_file()
        else {
            return Ok(None);
        };
        let path = path.into_path().map_err(|e| e.to_string())?;
        let contents = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        Ok(Some(contents))
    })
    .await
    .map_err(|e| e.to_string())?
}
