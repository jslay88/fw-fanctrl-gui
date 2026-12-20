//! Orchestration layer between the IPC requests and the service clients.
//!
//! Holds the trait objects so every operation is testable with mocks; the
//! `daemon` module only delegates here.

use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

use crate::backup::BackupStore;
use crate::config::validate_config;
use crate::config_edit::{set_default_strategy, set_discharging_strategy};
use crate::fanctrl::{FanctrlClient, FanctrlError};
use crate::hwmon::HwmonReader;
use crate::models::{
    BackupEntry, FanctrlConfig, FanctrlState, ProbeStatus, ServiceStatus, TelemetrySnapshot,
};
use crate::power::{PowerReader, PowerState};
use crate::systemd::{SystemdClient, UnitAction};

/// A user-facing error; crosses IPC as its display string.
#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error(transparent)]
    Fanctrl(#[from] FanctrlError),
    #[error(transparent)]
    Systemd(#[from] crate::systemd::SystemdError),
    #[error(transparent)]
    Backup(#[from] crate::backup::BackupError),
    #[error("invalid configuration: {}", .0.join("; "))]
    InvalidConfig(Vec<String>),
    #[error("{0}")]
    InvalidRole(String),
}

/// A use for a strategy that is stored in the service configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Role {
    Default,
    Battery,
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
    /// The last switch did not reach the service and is still to be made.
    retry: bool,
    /// Last observed power state, to detect transitions.
    last_state: Option<PowerState>,
    /// Charge percentage at which the battery counts as charged (`None` = off).
    ///
    /// For batteries with a charge limit that never report `Full`, the kernel
    /// keeps the status at `Charging` indefinitely; this treats them as idle.
    charged_threshold: Option<u8>,
}

impl ChargingOverride {
    /// Leaves the choice of strategy to the user until the next transition.
    fn release(&mut self) {
        self.applied = false;
        self.retry = false;
    }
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
        self.charging.lock().unwrap().release();
        Ok(())
    }

    pub fn reset_strategy(&self) -> Result<(), CoreError> {
        self.fanctrl.reset_strategy()?;
        self.charging.lock().unwrap().release();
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

    /// Gives a role to a strategy, or to none if the name is empty. Edits what
    /// the service runs now, so nothing changed since is undone.
    pub fn assign_role(&self, role: Role, name: &str) -> Result<(), CoreError> {
        let current = self.fanctrl.state()?.configuration.data;
        let edit = match role {
            Role::Default => set_default_strategy,
            Role::Battery => set_discharging_strategy,
        };
        let next = edit(&current, name).map_err(CoreError::InvalidRole)?;
        validate_config(&next).map_err(CoreError::InvalidConfig)?;
        let _ = self.backups.save(&current);
        Ok(self.fanctrl.set_config(&next)?)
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
        charging.strategy = strategy.filter(|s| !s.is_empty()).map(str::to_owned);
        let state = self.effective_power_state(charging.charged_threshold);
        self.switch_for(state, &mut charging)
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
        let state = self.effective_power_state(threshold);
        if charging.applied == (state == PowerState::Charging) {
            return Ok(());
        }
        self.switch_for(state, &mut charging)
    }

    /// Reacts to battery state transitions; called from the telemetry poller.
    ///
    /// Applies the charging strategy when charging starts and returns to the
    /// default when charging ends (unless the user picked a strategy manually
    /// in the meantime). Discharging is left to fw-fanctrl itself. A switch that
    /// failed because the service was unreachable is tried again.
    pub fn power_tick(&self) {
        let mut charging = self.charging.lock().unwrap();
        let state = self.effective_power_state(charging.charged_threshold);
        let previous = charging.last_state.replace(state);
        if previous != Some(state) || charging.retry {
            // Telemetry reports an unreachable service.
            let _ = self.switch_for(state, &mut charging);
        }
    }

    /// Puts the strategy that `state` calls for into effect: the charging
    /// strategy, or the default if the charging strategy is still applied.
    fn switch_for(
        &self,
        state: PowerState,
        charging: &mut ChargingOverride,
    ) -> Result<(), CoreError> {
        let wanted = charging
            .strategy
            .as_deref()
            .filter(|_| state == PowerState::Charging);
        let (result, applied) = match wanted {
            Some(name) => (self.fanctrl.set_strategy(name), true),
            None if charging.applied => (self.fanctrl.reset_strategy(), false),
            None => (Ok(()), false),
        };
        // The service refusing, say an unknown strategy, is final.
        charging.retry = !matches!(result, Ok(()) | Err(FanctrlError::Service(_)));
        result?;
        charging.applied = applied;
        Ok(())
    }

    /// Builds the periodic snapshot pushed to the window and tray.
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
mod tests;
