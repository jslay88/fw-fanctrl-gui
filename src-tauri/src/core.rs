//! Orchestration layer between the IPC commands and the service clients.
//!
//! Holds the trait objects so every operation is testable with mocks; the
//! `commands` module only delegates here.

use std::sync::Arc;

use crate::backup::BackupStore;
use crate::config::validate_config;
use crate::fanctrl::FanctrlClient;
use crate::hwmon::HwmonReader;
use crate::models::{
    BackupEntry, FanctrlConfig, FanctrlState, ProbeStatus, ServiceStatus, TelemetrySnapshot,
};
use crate::systemd::{SystemdClient, UnitAction};

/// A user-facing error message. All variants flatten to strings across IPC.
#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error(transparent)]
    Fanctrl(#[from] crate::fanctrl::FanctrlError),
    #[error(transparent)]
    Systemd(#[from] crate::systemd::SystemdError),
    #[error(transparent)]
    Backup(#[from] crate::backup::BackupError),
    #[error("invalid configuration: {}", .0.join("; "))]
    InvalidConfig(Vec<String>),
}

impl serde::Serialize for CoreError {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

/// Application core wiring the fanctrl, systemd, and hwmon boundaries together.
pub struct AppCore {
    fanctrl: Arc<dyn FanctrlClient>,
    systemd: Arc<dyn SystemdClient>,
    hwmon: Arc<dyn HwmonReader>,
    backups: BackupStore,
}

impl AppCore {
    pub fn new(
        fanctrl: Arc<dyn FanctrlClient>,
        systemd: Arc<dyn SystemdClient>,
        hwmon: Arc<dyn HwmonReader>,
        backups: BackupStore,
    ) -> Self {
        Self {
            fanctrl,
            systemd,
            hwmon,
            backups,
        }
    }

    pub fn state(&self) -> Result<FanctrlState, CoreError> {
        Ok(self.fanctrl.state()?)
    }

    pub fn probe(&self) -> ProbeStatus {
        self.fanctrl.probe()
    }

    pub fn set_strategy(&self, name: &str) -> Result<(), CoreError> {
        Ok(self.fanctrl.set_strategy(name)?)
    }

    pub fn reset_strategy(&self) -> Result<(), CoreError> {
        Ok(self.fanctrl.reset_strategy()?)
    }

    pub fn pause(&self) -> Result<(), CoreError> {
        Ok(self.fanctrl.pause()?)
    }

    pub fn resume(&self) -> Result<(), CoreError> {
        Ok(self.fanctrl.resume()?)
    }

    /// Validates the new config, backs up the current one, then applies.
    pub fn apply_config(&self, config: &FanctrlConfig) -> Result<(), CoreError> {
        validate_config(config).map_err(CoreError::InvalidConfig)?;

        // A failed backup should not block applying; the service still validates.
        if let Ok(current) = self.fanctrl.state() {
            let _ = self.backups.save(&current.configuration.data);
        }

        Ok(self.fanctrl.set_config(config)?)
    }

    pub fn list_backups(&self) -> Result<Vec<BackupEntry>, CoreError> {
        Ok(self.backups.list()?)
    }

    /// Restores a backup by name, running it through the same apply path.
    pub fn restore_backup(&self, name: &str) -> Result<(), CoreError> {
        let config = self.backups.read(name)?;
        self.apply_config(&config)
    }

    pub fn fan_rpms(&self) -> Vec<u32> {
        self.hwmon.fan_rpms()
    }

    pub fn service_status(&self) -> Result<ServiceStatus, CoreError> {
        Ok(self.systemd.status()?)
    }

    pub fn service_action(&self, action: UnitAction) -> Result<(), CoreError> {
        Ok(self.systemd.action(action)?)
    }

    /// Builds the periodic snapshot pushed to the frontend and tray.
    pub fn telemetry(&self) -> TelemetrySnapshot {
        match self.fanctrl.state() {
            Ok(state) => TelemetrySnapshot {
                state: Some(state),
                error: None,
                probe: ProbeStatus::Ready,
                fan_rpms: self.hwmon.fan_rpms(),
            },
            Err(e) => TelemetrySnapshot {
                state: None,
                error: Some(e.to_string()),
                probe: e.probe_status(),
                fan_rpms: self.hwmon.fan_rpms(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fanctrl::{FanctrlError, MockFanctrlClient};
    use crate::hwmon::MockHwmonReader;
    use crate::models::{ConfigurationInfo, CurvePoint, Strategy};
    use crate::systemd::MockSystemdClient;
    use mockall::predicate::eq;

    fn sample_config() -> FanctrlConfig {
        let mut strategies = indexmap::IndexMap::new();
        strategies.insert(
            "quiet".to_owned(),
            Strategy {
                fan_speed_update_frequency: Some(3),
                moving_average_interval: Some(30),
                speed_curve: vec![
                    CurvePoint { temp: 0, speed: 0 },
                    CurvePoint {
                        temp: 85,
                        speed: 100,
                    },
                ],
            },
        );
        FanctrlConfig {
            schema: None,
            default_strategy: "quiet".to_owned(),
            strategy_on_discharging: String::new(),
            strategies,
        }
    }

    fn sample_state() -> FanctrlState {
        FanctrlState {
            strategy: "quiet".to_owned(),
            is_default: true,
            speed: 20.0,
            temperature: 55.0,
            moving_average_temperature: 54.0,
            effective_temperature: 54.0,
            active: true,
            configuration: ConfigurationInfo {
                path: "/etc/fw-fanctrl/config.json".to_owned(),
                data: sample_config(),
            },
        }
    }

    struct CoreBuilder {
        fanctrl: MockFanctrlClient,
        systemd: MockSystemdClient,
        hwmon: MockHwmonReader,
        backups_dir: tempfile::TempDir,
    }

    impl CoreBuilder {
        fn new() -> Self {
            Self {
                fanctrl: MockFanctrlClient::new(),
                systemd: MockSystemdClient::new(),
                hwmon: MockHwmonReader::new(),
                backups_dir: tempfile::tempdir().unwrap(),
            }
        }

        fn build(self) -> (AppCore, BackupStore, tempfile::TempDir) {
            let store_for_asserts = BackupStore::new(self.backups_dir.path());
            let core = AppCore::new(
                Arc::new(self.fanctrl),
                Arc::new(self.systemd),
                Arc::new(self.hwmon),
                BackupStore::new(self.backups_dir.path()),
            );
            (core, store_for_asserts, self.backups_dir)
        }
    }

    #[test]
    fn apply_config_backs_up_current_then_applies() {
        let mut builder = CoreBuilder::new();
        builder
            .fanctrl
            .expect_state()
            .times(1)
            .returning(|| Ok(sample_state()));
        builder
            .fanctrl
            .expect_set_config()
            .with(eq(sample_config()))
            .times(1)
            .returning(|_| Ok(()));

        let (core, backups, _dir) = builder.build();
        core.apply_config(&sample_config()).unwrap();
        assert_eq!(backups.list().unwrap().len(), 1);
    }

    #[test]
    fn apply_config_rejects_invalid_config_without_touching_service() {
        let mut builder = CoreBuilder::new();
        builder.fanctrl.expect_state().never();
        builder.fanctrl.expect_set_config().never();

        let mut bad = sample_config();
        bad.default_strategy = "missing".to_owned();

        let (core, backups, _dir) = builder.build();
        let err = core.apply_config(&bad).unwrap_err();
        assert!(matches!(err, CoreError::InvalidConfig(_)));
        assert!(backups.list().unwrap().is_empty());
    }

    #[test]
    fn apply_config_proceeds_when_backup_source_unavailable() {
        let mut builder = CoreBuilder::new();
        builder
            .fanctrl
            .expect_state()
            .returning(|| Err(FanctrlError::ServiceDown("down".into())));
        builder
            .fanctrl
            .expect_set_config()
            .times(1)
            .returning(|_| Ok(()));

        let (core, backups, _dir) = builder.build();
        core.apply_config(&sample_config()).unwrap();
        assert!(backups.list().unwrap().is_empty());
    }

    #[test]
    fn restore_backup_applies_saved_config() {
        let mut builder = CoreBuilder::new();
        let saved = BackupStore::new(builder.backups_dir.path())
            .save(&sample_config())
            .unwrap();
        builder
            .fanctrl
            .expect_state()
            .returning(|| Ok(sample_state()));
        builder
            .fanctrl
            .expect_set_config()
            .with(eq(sample_config()))
            .times(1)
            .returning(|_| Ok(()));

        let (core, _backups, _dir) = builder.build();
        core.restore_backup(&saved.name).unwrap();
    }

    #[test]
    fn telemetry_reports_state_and_rpms_when_healthy() {
        let mut builder = CoreBuilder::new();
        builder
            .fanctrl
            .expect_state()
            .returning(|| Ok(sample_state()));
        builder.hwmon.expect_fan_rpms().returning(|| vec![2400]);

        let (core, _backups, _dir) = builder.build();
        let snapshot = core.telemetry();
        assert_eq!(snapshot.probe, ProbeStatus::Ready);
        assert_eq!(snapshot.fan_rpms, vec![2400]);
        assert!(snapshot.error.is_none());
        assert_eq!(snapshot.state.unwrap().strategy, "quiet");
    }

    #[test]
    fn telemetry_classifies_failures() {
        let mut builder = CoreBuilder::new();
        builder
            .fanctrl
            .expect_state()
            .returning(|| Err(FanctrlError::NotInstalled));
        builder.hwmon.expect_fan_rpms().returning(Vec::new);

        let (core, _backups, _dir) = builder.build();
        let snapshot = core.telemetry();
        assert_eq!(snapshot.probe, ProbeStatus::NotInstalled);
        assert!(snapshot.state.is_none());
        assert!(snapshot.error.is_some());
    }

    #[test]
    fn strategy_and_service_operations_delegate() {
        let mut builder = CoreBuilder::new();
        builder
            .fanctrl
            .expect_set_strategy()
            .with(eq("medium"))
            .times(1)
            .returning(|_| Ok(()));
        builder
            .fanctrl
            .expect_reset_strategy()
            .times(1)
            .returning(|| Ok(()));
        builder.fanctrl.expect_pause().times(1).returning(|| Ok(()));
        builder
            .fanctrl
            .expect_resume()
            .times(1)
            .returning(|| Ok(()));
        builder
            .systemd
            .expect_action()
            .with(eq(UnitAction::Restart))
            .times(1)
            .returning(|_| Ok(()));
        builder.systemd.expect_status().times(1).returning(|| {
            Ok(ServiceStatus {
                active_state: "active".to_owned(),
                enabled_state: "enabled".to_owned(),
            })
        });

        let (core, _backups, _dir) = builder.build();
        core.set_strategy("medium").unwrap();
        core.reset_strategy().unwrap();
        core.pause().unwrap();
        core.resume().unwrap();
        core.service_action(UnitAction::Restart).unwrap();
        assert_eq!(core.service_status().unwrap().active_state, "active");
    }
}
