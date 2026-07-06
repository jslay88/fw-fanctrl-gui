//! [`PowerReader`] implementation reading `/sys/class/power_supply/BAT*/status`.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use super::{PowerReader, PowerState};

/// Reads the battery status file exposed by the kernel.
pub struct SysfsPowerReader {
    root: PathBuf,
    battery_dir: OnceLock<Option<PathBuf>>,
}

impl SysfsPowerReader {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            battery_dir: OnceLock::new(),
        }
    }

    /// Locates the first battery directory once; supplies are stable per boot.
    fn battery_dir(&self) -> Option<&Path> {
        self.battery_dir
            .get_or_init(|| find_battery_dir(&self.root))
            .as_deref()
    }
}

impl Default for SysfsPowerReader {
    fn default() -> Self {
        Self::new("/sys/class/power_supply")
    }
}

fn find_battery_dir(root: &Path) -> Option<PathBuf> {
    let entries = fs::read_dir(root).ok()?;
    let mut batteries: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|dir| {
            dir.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("BAT"))
                && dir.join("status").exists()
        })
        .collect();
    batteries.sort();
    batteries.into_iter().next()
}

fn parse_status(raw: &str) -> PowerState {
    match raw.trim() {
        "Charging" => PowerState::Charging,
        "Discharging" => PowerState::Discharging,
        "Full" | "Not charging" => PowerState::AcIdle,
        _ => PowerState::Unknown,
    }
}

impl PowerReader for SysfsPowerReader {
    fn power_state(&self) -> PowerState {
        let Some(dir) = self.battery_dir() else {
            return PowerState::Unknown;
        };
        match fs::read_to_string(dir.join("status")) {
            Ok(raw) => parse_status(&raw),
            Err(_) => PowerState::Unknown,
        }
    }

    fn capacity(&self) -> Option<u8> {
        let raw = fs::read_to_string(self.battery_dir()?.join("capacity")).ok()?;
        raw.trim().parse().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_supply(batteries: &[(&str, &str)]) -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        for (name, status) in batteries {
            let dir = root.path().join(name);
            fs::create_dir(&dir).unwrap();
            fs::write(dir.join("status"), format!("{status}\n")).unwrap();
        }
        root
    }

    #[test]
    fn reads_charging_state() {
        let root = fake_supply(&[("BAT1", "Charging")]);
        assert_eq!(
            SysfsPowerReader::new(root.path()).power_state(),
            PowerState::Charging
        );
    }

    #[test]
    fn maps_full_and_not_charging_to_ac_idle() {
        for status in ["Full", "Not charging"] {
            let root = fake_supply(&[("BAT0", status)]);
            assert_eq!(
                SysfsPowerReader::new(root.path()).power_state(),
                PowerState::AcIdle
            );
        }
    }

    #[test]
    fn reads_discharging_state() {
        let root = fake_supply(&[("BAT0", "Discharging")]);
        assert_eq!(
            SysfsPowerReader::new(root.path()).power_state(),
            PowerState::Discharging
        );
    }

    #[test]
    fn unknown_when_no_battery_or_unreadable() {
        let root = tempfile::tempdir().unwrap();
        assert_eq!(
            SysfsPowerReader::new(root.path()).power_state(),
            PowerState::Unknown
        );
        assert_eq!(
            SysfsPowerReader::new("/nonexistent/power-root").power_state(),
            PowerState::Unknown
        );
    }

    #[test]
    fn picks_first_battery_by_name() {
        let root = fake_supply(&[("BAT1", "Discharging"), ("BAT0", "Charging")]);
        assert_eq!(
            SysfsPowerReader::new(root.path()).power_state(),
            PowerState::Charging
        );
    }

    #[test]
    fn reads_capacity_percentage() {
        let root = fake_supply(&[("BAT0", "Charging")]);
        fs::write(root.path().join("BAT0").join("capacity"), "79\n").unwrap();
        assert_eq!(SysfsPowerReader::new(root.path()).capacity(), Some(79));
    }

    #[test]
    fn capacity_is_none_when_missing_or_invalid() {
        let root = fake_supply(&[("BAT0", "Charging")]);
        assert_eq!(SysfsPowerReader::new(root.path()).capacity(), None);

        fs::write(root.path().join("BAT0").join("capacity"), "garbage\n").unwrap();
        assert_eq!(SysfsPowerReader::new(root.path()).capacity(), None);

        let empty = tempfile::tempdir().unwrap();
        assert_eq!(SysfsPowerReader::new(empty.path()).capacity(), None);
    }
}
