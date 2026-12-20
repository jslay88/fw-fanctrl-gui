use super::*;
use crate::fanctrl::MockFanctrlClient;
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
    assert_eq!(backups.list().unwrap(), []);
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
    assert_eq!(backups.list().unwrap(), []);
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

fn down() -> FanctrlError {
    FanctrlError::ServiceDown("down".to_owned())
}

/// Makes the service unreachable for the first `failures` strategy switches.
fn switches_after(builder: &mut CoreBuilder, failures: usize) {
    let mut calls = mockall::Sequence::new();
    builder
        .fanctrl
        .expect_set_strategy()
        .with(eq("performance"))
        .times(failures)
        .in_sequence(&mut calls)
        .returning(|_| Err(down()));
    builder
        .fanctrl
        .expect_set_strategy()
        .with(eq("performance"))
        .times(1)
        .in_sequence(&mut calls)
        .returning(|_| Ok(()));
}

#[test]
fn the_charging_strategy_is_applied_once_the_service_is_reachable() {
    let mut builder = CoreBuilder::new();
    builder.power_sequence(vec![PowerState::Charging]);
    switches_after(&mut builder, 3);

    let (core, _backups, _dir) = builder.build();
    assert!(core.set_charging_strategy(Some("performance")).is_err());
    for _ in 0..5 {
        core.power_tick();
    }
}

#[test]
fn the_default_returns_once_the_service_is_reachable() {
    let mut builder = CoreBuilder::new();
    builder.power_sequence(vec![PowerState::Charging, PowerState::AcIdle]);
    builder
        .fanctrl
        .expect_set_strategy()
        .times(1)
        .returning(|_| Ok(()));
    let mut calls = mockall::Sequence::new();
    for result in [Err(down()), Ok(())] {
        builder
            .fanctrl
            .expect_reset_strategy()
            .times(1)
            .in_sequence(&mut calls)
            .return_once(|| result);
    }

    let (core, _backups, _dir) = builder.build();
    core.set_charging_strategy(Some("performance")).unwrap();
    for _ in 0..4 {
        core.power_tick();
    }
}

#[test]
fn a_manual_choice_ends_the_retries() {
    let mut builder = CoreBuilder::new();
    builder.power_sequence(vec![PowerState::Charging]);
    builder
        .fanctrl
        .expect_set_strategy()
        .with(eq("performance"))
        .times(2)
        .returning(|_| Err(down()));
    builder
        .fanctrl
        .expect_set_strategy()
        .with(eq("medium"))
        .times(1)
        .returning(|_| Ok(()));

    let (core, _backups, _dir) = builder.build();
    assert!(core.set_charging_strategy(Some("performance")).is_err());
    core.power_tick();
    core.set_strategy("medium").unwrap();
    core.power_tick();
}

#[test]
fn a_strategy_the_service_refuses_is_not_retried() {
    let mut builder = CoreBuilder::new();
    builder.power_sequence(vec![PowerState::AcIdle, PowerState::Charging]);
    builder
        .fanctrl
        .expect_set_strategy()
        .times(1)
        .returning(|_| Err(FanctrlError::Service("unknown strategy".to_owned())));

    let (core, _backups, _dir) = builder.build();
    core.set_charging_strategy(Some("gone")).unwrap();
    for _ in 0..3 {
        core.power_tick();
    }
}

#[test]
fn roles_are_assigned_in_the_current_configuration() {
    let mut builder = CoreBuilder::new();
    builder
        .fanctrl
        .expect_state()
        .returning(|| Ok(sample_state()));
    builder
        .fanctrl
        .expect_set_config()
        .withf(|config| config.strategy_on_discharging == "quiet")
        .times(1)
        .returning(|_| Ok(()));

    let (core, backups, _dir) = builder.build();
    core.assign_role(Role::Battery, "quiet").unwrap();
    assert_eq!(backups.list().unwrap().len(), 1);

    let refused = core.assign_role(Role::Default, "gone").unwrap_err();
    assert!(matches!(refused, CoreError::InvalidRole(_)));
}
