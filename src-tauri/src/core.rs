//! Orchestration layer between the IPC commands and the service clients.
//!
//! Holds the trait objects so every operation is testable with mocks; the
//! `commands` module only delegates here.

use std::sync::{Arc, Mutex};

use crate::backup::BackupStore;
use crate::config::validate_config;
use crate::fanctrl::FanctrlClient;
use crate::hwmon::HwmonReader;
use crate::models::{
    BackupEntry, FanctrlConfig, FanctrlState, ProbeStatus, ServiceStatus, TelemetrySnapshot,
};
use crate::power::{PowerReader, PowerState};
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

/// Tracking for the app-level "strategy while charging" feature.
///
/// fw-fanctrl only distinguishes discharging from everything else, so the app
/// switches strategies itself on charge transitions.
#[derive(Debug, Default)]
struct ChargingOverride {
    /// Strategy to apply while the battery is charging (`None` = disabled).
    strategy: Option<String>,
    /// Whether the current fanctrl strategy was set by us on a charge transition.
    applied: bool,
    /// Last observed power state, to detect transitions.
    last_state: Option<PowerState>,
    /// Charge percentage at which the battery counts as charged (`None` = off).
    ///
    /// For batteries with a charge limit that never report `Full`, the kernel
    /// keeps the status at `Charging` indefinitely; this treats them as idle.
    charged_threshold: Option<u8>,
}

/// Application core wiring the fanctrl, systemd, hwmon, and power boundaries.
pub struct AppCore {
    fanctrl: Arc<dyn FanctrlClient>,
    systemd: Arc<dyn SystemdClient>,
    hwmon: Arc<dyn HwmonReader>,
    power: Arc<dyn PowerReader>,
    backups: BackupStore,
    charging: Mutex<ChargingOverride>,
}

impl AppCore {
    pub fn new(
        fanctrl: Arc<dyn FanctrlClient>,
        systemd: Arc<dyn SystemdClient>,
        hwmon: Arc<dyn HwmonReader>,
        power: Arc<dyn PowerReader>,
        backups: BackupStore,
    ) -> Self {
        Self {
            fanctrl,
            systemd,
            hwmon,
            power,
            backups,
            charging: Mutex::new(ChargingOverride::default()),
        }
    }

    pub fn state(&self) -> Result<FanctrlState, CoreError> {
        Ok(self.fanctrl.state()?)
    }

    pub fn probe(&self) -> ProbeStatus {
        self.fanctrl.probe()
    }

    /// Sets the strategy at the user's request, releasing any charging override
    /// so a later charge-end transition won't stomp the manual choice.
    pub fn set_strategy(&self, name: &str) -> Result<(), CoreError> {
        self.fanctrl.set_strategy(name)?;
        self.charging.lock().unwrap().applied = false;
        Ok(())
    }

    pub fn reset_strategy(&self) -> Result<(), CoreError> {
        self.fanctrl.reset_strategy()?;
        self.charging.lock().unwrap().applied = false;
        Ok(())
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

    /// The power state after applying the charged-percentage threshold: a
    /// battery held at its charge limit reports `Charging` forever, so above
    /// the threshold it is treated as idle on AC.
    fn effective_power_state(&self, charged_threshold: Option<u8>) -> PowerState {
        let raw = self.power.power_state();
        if raw != PowerState::Charging {
            return raw;
        }
        match (charged_threshold, self.power.capacity()) {
            (Some(limit), Some(capacity)) if capacity >= limit => PowerState::AcIdle,
            _ => PowerState::Charging,
        }
    }

    /// Configures the strategy to use while the battery is charging
    /// (`None` disables the feature), applying or releasing it immediately
    /// when the battery is already charging.
    pub fn set_charging_strategy(&self, strategy: Option<&str>) -> Result<(), CoreError> {
        let mut charging = self.charging.lock().unwrap();
        let currently_charging =
            self.effective_power_state(charging.charged_threshold) == PowerState::Charging;
        let was_applied = charging.applied;
        charging.strategy = strategy.filter(|s| !s.is_empty()).map(str::to_owned);

        if currently_charging {
            if let Some(name) = &charging.strategy {
                self.fanctrl.set_strategy(name)?;
                charging.applied = true;
            } else if was_applied {
                self.fanctrl.reset_strategy()?;
                charging.applied = false;
            }
        }
        Ok(())
    }

    /// Configures the charged-percentage threshold (`None` disables it) and
    /// immediately applies or releases the charging strategy if the effective
    /// power state changed as a result. Values are clamped to 1-99: 0 would
    /// always trigger and 100+ could never release on charge-limited batteries.
    pub fn set_charged_threshold(&self, threshold: Option<u8>) -> Result<(), CoreError> {
        let threshold = threshold.map(|t| t.clamp(1, 99));
        let mut charging = self.charging.lock().unwrap();
        charging.charged_threshold = threshold;
        if charging.strategy.is_none() {
            return Ok(());
        }

        let effectively_charging = self.effective_power_state(threshold) == PowerState::Charging;
        if effectively_charging && !charging.applied {
            if let Some(name) = &charging.strategy {
                self.fanctrl.set_strategy(name)?;
                charging.applied = true;
            }
        } else if !effectively_charging && charging.applied {
            self.fanctrl.reset_strategy()?;
            charging.applied = false;
        }
        Ok(())
    }

    /// Reacts to battery state transitions; called from the telemetry poller.
    ///
    /// Applies the charging strategy when charging starts and returns to the
    /// default when charging ends (unless the user picked a strategy manually
    /// in the meantime). Discharging is left to fw-fanctrl itself.
    pub fn power_tick(&self) {
        let mut charging = self.charging.lock().unwrap();
        let state = self.effective_power_state(charging.charged_threshold);
        let previous = charging.last_state.replace(state);
        if previous == Some(state) || charging.strategy.is_none() {
            return;
        }

        if state == PowerState::Charging {
            if let Some(name) = charging.strategy.clone() {
                if self.fanctrl.set_strategy(&name).is_ok() {
                    charging.applied = true;
                }
            }
        } else if previous == Some(PowerState::Charging)
            && charging.applied
            && self.fanctrl.reset_strategy().is_ok()
        {
            charging.applied = false;
        }
    }

    /// Builds the periodic snapshot pushed to the frontend and tray.
    pub fn telemetry(&self) -> TelemetrySnapshot {
        let threshold = self.charging.lock().unwrap().charged_threshold;
        let power = self.effective_power_state(threshold);
        match self.fanctrl.state() {
            Ok(state) => TelemetrySnapshot {
                state: Some(state),
                error: None,
                probe: ProbeStatus::Ready,
                fan_rpms: self.hwmon.fan_rpms(),
                power,
            },
            Err(e) => TelemetrySnapshot {
                state: None,
                error: Some(e.to_string()),
                probe: e.probe_status(),
                fan_rpms: self.hwmon.fan_rpms(),
                power,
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
    use crate::power::MockPowerReader;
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
        power: MockPowerReader,
        backups_dir: tempfile::TempDir,
    }

    impl CoreBuilder {
        fn new() -> Self {
            let mut power = MockPowerReader::new();
            power.expect_power_state().returning(|| PowerState::Unknown);
            power.expect_capacity().returning(|| None);
            Self {
                fanctrl: MockFanctrlClient::new(),
                systemd: MockSystemdClient::new(),
                hwmon: MockHwmonReader::new(),
                power,
                backups_dir: tempfile::tempdir().unwrap(),
            }
        }

        /// Replaces the default power mock with one that plays back `states`
        /// in order (repeating the final state).
        fn power_sequence(&mut self, states: Vec<PowerState>) {
            self.power_sequence_with_capacity(states, None);
        }

        /// Like [`Self::power_sequence`], with a fixed battery capacity.
        fn power_sequence_with_capacity(&mut self, states: Vec<PowerState>, capacity: Option<u8>) {
            let mut power = MockPowerReader::new();
            let index = std::sync::atomic::AtomicUsize::new(0);
            power.expect_power_state().returning(move || {
                let i = index.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                states[i.min(states.len() - 1)]
            });
            power.expect_capacity().returning(move || capacity);
            self.power = power;
        }

        fn build(self) -> (AppCore, BackupStore, tempfile::TempDir) {
            let store_for_asserts = BackupStore::new(self.backups_dir.path());
            let core = AppCore::new(
                Arc::new(self.fanctrl),
                Arc::new(self.systemd),
                Arc::new(self.hwmon),
                Arc::new(self.power),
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
    fn power_tick_applies_charging_strategy_on_transition() {
        let mut builder = CoreBuilder::new();
        builder.power_sequence(vec![
            PowerState::AcIdle,   // set_charging_strategy probe (not charging)
            PowerState::AcIdle,   // tick 1: baseline
            PowerState::Charging, // tick 2: plug in -> apply
            PowerState::Charging, // tick 3: no transition -> no call
            PowerState::AcIdle,   // tick 4: charge complete -> reset
        ]);
        builder
            .fanctrl
            .expect_set_strategy()
            .with(eq("performance"))
            .times(1)
            .returning(|_| Ok(()));
        builder
            .fanctrl
            .expect_reset_strategy()
            .times(1)
            .returning(|| Ok(()));

        let (core, _backups, _dir) = builder.build();
        core.set_charging_strategy(Some("performance")).unwrap();
        for _ in 0..4 {
            core.power_tick();
        }
    }

    #[test]
    fn power_tick_does_nothing_when_feature_disabled() {
        let mut builder = CoreBuilder::new();
        builder.power_sequence(vec![PowerState::Discharging, PowerState::Charging]);
        builder.fanctrl.expect_set_strategy().never();
        builder.fanctrl.expect_reset_strategy().never();

        let (core, _backups, _dir) = builder.build();
        core.power_tick();
        core.power_tick();
    }

    #[test]
    fn manual_strategy_choice_survives_charge_end() {
        let mut builder = CoreBuilder::new();
        builder.power_sequence(vec![
            PowerState::AcIdle,   // set_charging_strategy probe
            PowerState::Charging, // tick 1: apply override
            PowerState::Charging, // manual set_strategy clears override
            PowerState::AcIdle,   // tick 2: must NOT reset
        ]);
        builder
            .fanctrl
            .expect_set_strategy()
            .times(2)
            .returning(|_| Ok(()));
        builder.fanctrl.expect_reset_strategy().never();

        let (core, _backups, _dir) = builder.build();
        core.set_charging_strategy(Some("performance")).unwrap();
        core.power_tick();
        core.set_strategy("medium").unwrap();
        core.power_tick();
    }

    #[test]
    fn set_charging_strategy_applies_immediately_while_charging() {
        let mut builder = CoreBuilder::new();
        builder.power_sequence(vec![
            PowerState::Charging, // enable while charging -> apply now
            PowerState::Charging, // disable while charging -> reset now
        ]);
        builder
            .fanctrl
            .expect_set_strategy()
            .with(eq("performance"))
            .times(1)
            .returning(|_| Ok(()));
        builder
            .fanctrl
            .expect_reset_strategy()
            .times(1)
            .returning(|| Ok(()));

        let (core, _backups, _dir) = builder.build();
        core.set_charging_strategy(Some("performance")).unwrap();
        core.set_charging_strategy(None).unwrap();
    }

    #[test]
    fn charging_counts_as_charged_above_threshold() {
        let mut builder = CoreBuilder::new();
        // Battery pinned at 80% by a charge limit: status stays Charging.
        builder.power_sequence_with_capacity(vec![PowerState::Charging], Some(80));
        builder.fanctrl.expect_set_strategy().never();
        builder.fanctrl.expect_reset_strategy().never();
        builder
            .fanctrl
            .expect_state()
            .returning(|| Ok(sample_state()));
        builder.hwmon.expect_fan_rpms().returning(Vec::new);

        let (core, _backups, _dir) = builder.build();
        core.set_charged_threshold(Some(80)).unwrap();
        core.set_charging_strategy(Some("performance")).unwrap();
        core.power_tick();
        assert_eq!(core.telemetry().power, PowerState::AcIdle);
    }

    #[test]
    fn charging_strategy_applies_below_threshold() {
        let mut builder = CoreBuilder::new();
        builder.power_sequence_with_capacity(vec![PowerState::Charging], Some(50));
        builder
            .fanctrl
            .expect_set_strategy()
            .with(eq("performance"))
            .times(1)
            .returning(|_| Ok(()));

        let (core, _backups, _dir) = builder.build();
        core.set_charged_threshold(Some(80)).unwrap();
        core.set_charging_strategy(Some("performance")).unwrap();
    }

    #[test]
    fn enabling_threshold_releases_active_override() {
        let mut builder = CoreBuilder::new();
        builder.power_sequence_with_capacity(vec![PowerState::Charging], Some(85));
        builder
            .fanctrl
            .expect_set_strategy()
            .times(1)
            .returning(|_| Ok(()));
        builder
            .fanctrl
            .expect_reset_strategy()
            .times(1)
            .returning(|| Ok(()));

        let (core, _backups, _dir) = builder.build();
        // No threshold yet: the override applies while charging.
        core.set_charging_strategy(Some("performance")).unwrap();
        // Threshold below current capacity: battery counts as charged -> reset.
        core.set_charged_threshold(Some(80)).unwrap();
    }

    #[test]
    fn disabling_threshold_reapplies_override_while_charging() {
        let mut builder = CoreBuilder::new();
        builder.power_sequence_with_capacity(vec![PowerState::Charging], Some(85));
        builder
            .fanctrl
            .expect_set_strategy()
            .with(eq("performance"))
            .times(1)
            .returning(|_| Ok(()));

        let (core, _backups, _dir) = builder.build();
        core.set_charged_threshold(Some(80)).unwrap();
        core.set_charging_strategy(Some("performance")).unwrap(); // no-op: counts as charged
        core.set_charged_threshold(None).unwrap(); // raw Charging again -> apply
    }

    #[test]
    fn threshold_is_clamped_to_valid_percentages() {
        let mut builder = CoreBuilder::new();
        // 99% battery pinned by a charge limit, still reporting Charging.
        builder.power_sequence_with_capacity(vec![PowerState::Charging], Some(99));
        builder.fanctrl.expect_set_strategy().never();

        let (core, _backups, _dir) = builder.build();
        // 150 clamps to 99, so 99% capacity counts as charged -> no apply.
        core.set_charged_threshold(Some(150)).unwrap();
        core.set_charging_strategy(Some("performance")).unwrap();
    }

    #[test]
    fn threshold_is_inert_without_charging_strategy() {
        let mut builder = CoreBuilder::new();
        builder.power_sequence_with_capacity(vec![PowerState::Charging], Some(85));
        builder.fanctrl.expect_set_strategy().never();
        builder.fanctrl.expect_reset_strategy().never();

        let (core, _backups, _dir) = builder.build();
        core.set_charged_threshold(Some(80)).unwrap();
        core.set_charged_threshold(None).unwrap();
    }

    #[test]
    fn telemetry_includes_power_state() {
        let mut builder = CoreBuilder::new();
        builder.power_sequence(vec![PowerState::Charging]);
        builder
            .fanctrl
            .expect_state()
            .returning(|| Ok(sample_state()));
        builder.hwmon.expect_fan_rpms().returning(Vec::new);

        let (core, _backups, _dir) = builder.build();
        assert_eq!(core.telemetry().power, PowerState::Charging);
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
