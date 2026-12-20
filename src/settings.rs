//! App settings, persisted as JSON by the tray process.
//!
//! The file location and layout match what releases up to 0.1.x wrote, so
//! existing settings carry over.

use std::fs;
use std::io;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

const APP_DIR: &str = "dev.jslay.fw-fanctrl-gui";
const KEY: &str = "settings";

pub const MIN_POLL_INTERVAL_MS: u64 = 500;
pub const MAX_POLL_INTERVAL_MS: u64 = 10_000;

/// Which theme to show; `System` follows the desktop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemePreference {
    #[default]
    System,
    Light,
    Dark,
}

/// User preferences.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub theme: ThemePreference,
    pub start_minimized: bool,
    pub poll_interval_ms: u64,
    /// Strategy applied while the battery is charging (empty = disabled).
    pub charging_strategy: String,
    /// Treat the battery as charged at `charged_threshold_percent`. With a
    /// charge limit the kernel reports "Charging" indefinitely; this lets the
    /// charging strategy release once the limit is reached.
    pub charged_threshold_enabled: bool,
    /// Charge percentage at which the battery counts as charged.
    pub charged_threshold_percent: u8,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: ThemePreference::System,
            start_minimized: false,
            poll_interval_ms: 2000,
            charging_strategy: String::new(),
            charged_threshold_enabled: false,
            charged_threshold_percent: 80,
        }
    }
}

impl AppSettings {
    /// The charged threshold to apply (`None` = disabled), clamped to 1-99.
    pub fn charged_threshold(&self) -> Option<u8> {
        self.charged_threshold_enabled
            .then(|| self.charged_threshold_percent.clamp(1, 99))
    }

    /// The charging strategy to apply (`None` = disabled).
    pub fn charging_strategy(&self) -> Option<&str> {
        (!self.charging_strategy.is_empty()).then_some(self.charging_strategy.as_str())
    }
}

/// Reads and writes the settings file.
pub struct SettingsStore {
    path: PathBuf,
}

impl SettingsStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Store in the user's XDG data directory.
    pub fn default_location() -> Self {
        let base = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::home_dir().map(|home| home.join(".local/share")))
            .unwrap_or_else(|| PathBuf::from("."));
        Self::new(base.join(APP_DIR).join("settings.json"))
    }

    /// Loads settings. Fields that are missing or malformed fall back to their
    /// defaults individually, so one bad value does not discard the rest.
    pub fn load(&self) -> AppSettings {
        let Some(Value::Object(saved)) = fs::read_to_string(&self.path)
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .and_then(|mut root| root.get_mut(KEY).map(Value::take))
        else {
            return AppSettings::default();
        };

        let mut accepted = Map::new();
        for (key, value) in saved {
            let mut candidate = accepted.clone();
            candidate.insert(key, value);
            if serde_json::from_value::<AppSettings>(Value::Object(candidate.clone())).is_ok() {
                accepted = candidate;
            }
        }
        serde_json::from_value(Value::Object(accepted)).unwrap_or_default()
    }

    /// Writes settings atomically.
    pub fn save(&self, settings: &AppSettings) -> io::Result<()> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        let json = serde_json::to_string_pretty(&serde_json::json!({ KEY: settings }))?;
        let temporary = self.path.with_extension("json.tmp");
        fs::write(&temporary, json)?;
        fs::rename(temporary, &self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (tempfile::TempDir, SettingsStore) {
        let dir = tempfile::tempdir().unwrap();
        let store = SettingsStore::new(dir.path().join("nested/settings.json"));
        (dir, store)
    }

    #[test]
    fn missing_file_yields_defaults() {
        let (_dir, store) = store();
        assert_eq!(store.load(), AppSettings::default());
    }

    #[test]
    fn round_trips() {
        let (_dir, store) = store();
        let settings = AppSettings {
            theme: ThemePreference::Dark,
            charging_strategy: "agile".to_owned(),
            ..AppSettings::default()
        };
        store.save(&settings).unwrap();
        assert_eq!(store.load(), settings);
    }

    #[test]
    fn reads_files_written_by_the_tauri_releases() {
        let (dir, _) = store();
        let path = dir.path().join("settings.json");
        fs::write(
            &path,
            r#"{"settings":{"chargedThresholdEnabled":true,"chargedThresholdPercent":90,
                "chargingStrategy":"very-agile","pollIntervalMs":1000,
                "startMinimized":true,"theme":"system"}}"#,
        )
        .unwrap();
        let settings = SettingsStore::new(path).load();
        assert_eq!(settings.charging_strategy(), Some("very-agile"));
        assert_eq!(settings.charged_threshold(), Some(90));
        assert_eq!(settings.poll_interval_ms, 1000);
        assert!(settings.start_minimized);
    }

    #[test]
    fn a_malformed_field_keeps_the_others() {
        let (dir, _) = store();
        let path = dir.path().join("settings.json");
        fs::write(
            &path,
            r#"{"settings":{"pollIntervalMs":"fast","startMinimized":true}}"#,
        )
        .unwrap();
        let settings = SettingsStore::new(path).load();
        assert_eq!(settings.poll_interval_ms, 2000);
        assert!(settings.start_minimized);
    }

    #[test]
    fn threshold_is_clamped_and_optional() {
        let mut settings = AppSettings::default();
        assert_eq!(settings.charged_threshold(), None);
        settings.charged_threshold_enabled = true;
        settings.charged_threshold_percent = 100;
        assert_eq!(settings.charged_threshold(), Some(99));
        settings.charged_threshold_percent = 0;
        assert_eq!(settings.charged_threshold(), Some(1));
    }
}
