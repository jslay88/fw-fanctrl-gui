//! Local known-good configuration backups, written before every `set_config`.
//!
//! Backups live in `$XDG_STATE_HOME/fw-fanctrl-gui/backups` (or
//! `~/.local/state/...`) as timestamped JSON files; only the newest N are kept.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::models::{BackupEntry, FanctrlConfig};

const DEFAULT_KEEP: usize = 10;

/// Errors from the backup store.
#[derive(Debug, thiserror::Error)]
pub enum BackupError {
    #[error("backup I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid backup name: {0}")]
    InvalidName(String),
    #[error("backup is not a valid configuration: {0}")]
    Corrupt(String),
}

/// Stores and retrieves configuration backups on the local filesystem.
pub struct BackupStore {
    dir: PathBuf,
    keep: usize,
}

impl BackupStore {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            keep: DEFAULT_KEEP,
        }
    }

    /// Creates a store rooted in the user's XDG state directory.
    pub fn default_location() -> Self {
        let base = std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::home_dir().map(|home| home.join(".local/state")))
            .unwrap_or_else(|| PathBuf::from("."));
        Self::new(base.join("fw-fanctrl-gui/backups"))
    }

    /// Saves a config as a new timestamped backup and prunes old ones.
    pub fn save(&self, config: &FanctrlConfig) -> Result<BackupEntry, BackupError> {
        fs::create_dir_all(&self.dir)?;
        let created_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());

        // Suffix the name on collision so rapid saves within a second all survive.
        let mut name = format!("config-{created_at}.json");
        let mut counter = 1;
        while self.dir.join(&name).exists() {
            name = format!("config-{created_at}-{counter}.json");
            counter += 1;
        }

        let json = serde_json::to_string_pretty(config)
            .map_err(|e| BackupError::Corrupt(e.to_string()))?;
        fs::write(self.dir.join(&name), json)?;
        self.prune()?;

        Ok(BackupEntry { name, created_at })
    }

    /// Lists backups, newest first.
    pub fn list(&self) -> Result<Vec<BackupEntry>, BackupError> {
        if !self.dir.exists() {
            return Ok(Vec::new());
        }

        let mut entries: Vec<BackupEntry> = fs::read_dir(&self.dir)?
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                parse_timestamp(&name).map(|created_at| BackupEntry { name, created_at })
            })
            .collect();

        entries.sort_by(|a, b| (b.created_at, &b.name).cmp(&(a.created_at, &a.name)));
        Ok(entries)
    }

    /// Reads and parses a backup by name (rejecting path separators).
    pub fn read(&self, name: &str) -> Result<FanctrlConfig, BackupError> {
        if name.contains('/') || name.contains("..") {
            return Err(BackupError::InvalidName(name.to_owned()));
        }
        let raw = fs::read_to_string(self.dir.join(name))?;
        serde_json::from_str(&raw).map_err(|e| BackupError::Corrupt(e.to_string()))
    }

    fn prune(&self) -> Result<(), BackupError> {
        let entries = self.list()?;
        for stale in entries.iter().skip(self.keep) {
            fs::remove_file(self.dir.join(&stale.name))?;
        }
        Ok(())
    }
}

/// Extracts the Unix timestamp from a `config-<ts>[-n].json` file name.
fn parse_timestamp(name: &str) -> Option<u64> {
    let rest = name.strip_prefix("config-")?.strip_suffix(".json")?;
    let ts_part = rest.split('-').next()?;
    ts_part.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{CurvePoint, Strategy};

    fn sample_config() -> FanctrlConfig {
        let mut strategies = indexmap::IndexMap::new();
        strategies.insert(
            "quiet".to_owned(),
            Strategy {
                fan_speed_update_frequency: Some(3),
                moving_average_interval: Some(30),
                speed_curve: vec![CurvePoint { temp: 0, speed: 0 }],
            },
        );
        FanctrlConfig {
            schema: None,
            default_strategy: "quiet".to_owned(),
            strategy_on_discharging: String::new(),
            strategies,
        }
    }

    #[test]
    fn saves_lists_and_reads_backups() {
        let dir = tempfile::tempdir().unwrap();
        let store = BackupStore::new(dir.path());

        let entry = store.save(&sample_config()).unwrap();
        let listed = store.list().unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].name, entry.name);

        let restored = store.read(&entry.name).unwrap();
        assert_eq!(restored, sample_config());
    }

    #[test]
    fn rapid_saves_do_not_collide() {
        let dir = tempfile::tempdir().unwrap();
        let store = BackupStore::new(dir.path());
        let first = store.save(&sample_config()).unwrap();
        let second = store.save(&sample_config()).unwrap();
        assert_ne!(first.name, second.name);
        assert_eq!(store.list().unwrap().len(), 2);
    }

    #[test]
    fn prunes_to_keep_limit() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = BackupStore::new(dir.path());
        store.keep = 3;

        for _ in 0..5 {
            store.save(&sample_config()).unwrap();
        }
        assert_eq!(store.list().unwrap().len(), 3);
    }

    #[test]
    fn rejects_path_traversal_names() {
        let dir = tempfile::tempdir().unwrap();
        let store = BackupStore::new(dir.path());
        assert!(matches!(
            store.read("../etc/passwd"),
            Err(BackupError::InvalidName(_))
        ));
        assert!(matches!(
            store.read("sub/dir.json"),
            Err(BackupError::InvalidName(_))
        ));
    }

    #[test]
    fn list_is_empty_for_missing_directory() {
        let store = BackupStore::new("/nonexistent/backups-dir");
        assert!(store.list().unwrap().is_empty());
    }

    #[test]
    fn read_rejects_corrupt_backup() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("config-1.json"), "not json").unwrap();
        let store = BackupStore::new(dir.path());
        assert!(matches!(
            store.read("config-1.json"),
            Err(BackupError::Corrupt(_))
        ));
    }

    #[test]
    fn ignores_foreign_files_in_listing() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("notes.txt"), "hi").unwrap();
        let store = BackupStore::new(dir.path());
        store.save(&sample_config()).unwrap();
        assert_eq!(store.list().unwrap().len(), 1);
    }
}
