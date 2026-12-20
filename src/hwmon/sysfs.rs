//! [`HwmonReader`] implementation reading the Framework EC (`cros_ec`) hwmon
//! directory under sysfs.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use super::HwmonReader;

const EC_HWMON_NAME: &str = "cros_ec";

/// Reads fan RPM from `/sys/class/hwmon/hwmon*/fan*_input` on the `cros_ec` chip.
pub struct SysfsHwmonReader {
    root: PathBuf,
    ec_dir: OnceLock<Option<PathBuf>>,
}

impl SysfsHwmonReader {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            ec_dir: OnceLock::new(),
        }
    }

    /// Locates the `cros_ec` hwmon directory once; hwmon indices are stable for
    /// the lifetime of a boot.
    fn ec_dir(&self) -> Option<&Path> {
        self.ec_dir
            .get_or_init(|| find_ec_dir(&self.root))
            .as_deref()
    }
}

impl Default for SysfsHwmonReader {
    fn default() -> Self {
        Self::new("/sys/class/hwmon")
    }
}

fn find_ec_dir(root: &Path) -> Option<PathBuf> {
    let entries = fs::read_dir(root).ok()?;
    for entry in entries.flatten() {
        let dir = entry.path();
        let name_file = dir.join("name");
        if let Ok(name) = fs::read_to_string(&name_file) {
            if name.trim() == EC_HWMON_NAME {
                return Some(dir);
            }
        }
    }
    None
}

impl HwmonReader for SysfsHwmonReader {
    fn fan_rpms(&self) -> Vec<u32> {
        let Some(dir) = self.ec_dir() else {
            return Vec::new();
        };

        let mut rpms = Vec::new();
        for index in 1.. {
            let path = dir.join(format!("fan{index}_input"));
            match fs::read_to_string(&path) {
                Ok(raw) => match raw.trim().parse::<u32>() {
                    Ok(rpm) => rpms.push(rpm),
                    Err(_) => break,
                },
                Err(_) => break,
            }
        }
        rpms
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type FakeChip<'a> = (&'a str, &'a str, &'a [(&'a str, &'a str)]);

    fn fake_hwmon(dirs: &[FakeChip<'_>]) -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        for (dir_name, chip_name, files) in dirs {
            let dir = root.path().join(dir_name);
            fs::create_dir(&dir).unwrap();
            fs::write(dir.join("name"), format!("{chip_name}\n")).unwrap();
            for (file, contents) in *files {
                fs::write(dir.join(file), contents).unwrap();
            }
        }
        root
    }

    #[test]
    fn reads_all_fans_from_cros_ec() {
        let root = fake_hwmon(&[
            ("hwmon0", "acpitz", &[("temp1_input", "42000\n")]),
            (
                "hwmon1",
                "cros_ec",
                &[("fan1_input", "2450\n"), ("fan2_input", "2500\n")],
            ),
        ]);
        let reader = SysfsHwmonReader::new(root.path());
        assert_eq!(reader.fan_rpms(), vec![2450, 2500]);
    }

    #[test]
    fn returns_empty_when_no_cros_ec_chip() {
        let root = fake_hwmon(&[("hwmon0", "amdgpu", &[("fan1_input", "900\n")])]);
        let reader = SysfsHwmonReader::new(root.path());
        assert_eq!(reader.fan_rpms(), [0_u32; 0]);
    }

    #[test]
    fn returns_empty_for_missing_root() {
        let reader = SysfsHwmonReader::new("/nonexistent/hwmon-root");
        assert_eq!(reader.fan_rpms(), [0_u32; 0]);
    }

    #[test]
    fn stops_at_unreadable_fan_value() {
        let root = fake_hwmon(&[(
            "hwmon0",
            "cros_ec",
            &[("fan1_input", "1200\n"), ("fan2_input", "garbage\n")],
        )]);
        let reader = SysfsHwmonReader::new(root.path());
        assert_eq!(reader.fan_rpms(), vec![1200]);
    }
}
