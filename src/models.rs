//! Data models shared by the tray and window processes.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

/// A single point on a fan curve: fan `speed` (%) at `temp` (degrees C).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CurvePoint {
    pub temp: u8,
    pub speed: u8,
}

/// A named fan strategy from the fw-fanctrl configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Strategy {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fan_speed_update_frequency: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moving_average_interval: Option<u32>,
    pub speed_curve: Vec<CurvePoint>,
}

/// The full fw-fanctrl configuration (`/etc/fw-fanctrl/config.json`).
///
/// Strategy insertion order is preserved because fw-fanctrl documents strategies
/// as ranked from quietest to loudest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FanctrlConfig {
    #[serde(rename = "$schema", default, skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>,
    #[serde(rename = "defaultStrategy")]
    pub default_strategy: String,
    #[serde(rename = "strategyOnDischarging", default)]
    pub strategy_on_discharging: String,
    pub strategies: IndexMap<String, Strategy>,
}

/// Configuration info as reported by `fw-fanctrl print all`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigurationInfo {
    pub path: String,
    pub data: FanctrlConfig,
}

/// Live service state parsed from `fw-fanctrl --output-format JSON print all`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FanctrlState {
    pub strategy: String,
    #[serde(rename = "default")]
    pub is_default: bool,
    pub speed: f64,
    pub temperature: f64,
    pub moving_average_temperature: f64,
    pub effective_temperature: f64,
    pub active: bool,
    pub configuration: ConfigurationInfo,
}

/// systemd unit status for the fw-fanctrl service.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceStatus {
    /// Output of `systemctl is-active` (for example "active", "inactive", "failed").
    pub active_state: String,
    /// Output of `systemctl is-enabled` (for example "enabled", "disabled").
    pub enabled_state: String,
}

/// Result of probing the fw-fanctrl installation at startup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProbeStatus {
    /// CLI present, JSON API available, service reachable.
    Ready,
    /// CLI present but the service socket is unreachable.
    ServiceDown,
    /// CLI present but too old for the JSON API / `set_config`.
    Unsupported,
    /// The fw-fanctrl binary was not found.
    NotInstalled,
}

/// A saved configuration backup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupEntry {
    pub name: String,
    /// Unix timestamp (seconds) derived from the backup file name.
    pub created_at: u64,
}

/// Snapshot published by the telemetry poller.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TelemetrySnapshot {
    pub state: Option<FanctrlState>,
    pub error: Option<String>,
    pub probe: ProbeStatus,
    pub fan_rpms: Vec<u32>,
    pub power: crate::power::PowerState,
}

/// Sample values shared by tests across modules.
#[cfg(test)]
pub(crate) mod fixtures {
    use super::{
        ConfigurationInfo, CurvePoint, FanctrlConfig, FanctrlState, IndexMap, ProbeStatus,
        Strategy, TelemetrySnapshot,
    };
    use crate::power::PowerState;

    pub fn strategy(points: &[(u8, u8)]) -> Strategy {
        Strategy {
            fan_speed_update_frequency: Some(5),
            moving_average_interval: Some(30),
            speed_curve: points
                .iter()
                .map(|&(temp, speed)| CurvePoint { temp, speed })
                .collect(),
        }
    }

    /// Strategies `quiet` (default), `balanced`, and `agile`, in that order.
    pub fn config() -> FanctrlConfig {
        FanctrlConfig {
            schema: None,
            default_strategy: "quiet".to_owned(),
            strategy_on_discharging: String::new(),
            strategies: IndexMap::from([
                ("quiet".to_owned(), strategy(&[(0, 0), (50, 20), (85, 100)])),
                ("balanced".to_owned(), strategy(&[(0, 10), (80, 100)])),
                ("agile".to_owned(), strategy(&[(0, 15), (70, 100)])),
            ]),
        }
    }

    pub fn state() -> FanctrlState {
        FanctrlState {
            strategy: "quiet".to_owned(),
            is_default: true,
            speed: 20.0,
            temperature: 55.0,
            moving_average_temperature: 54.5,
            effective_temperature: 54.0,
            active: true,
            configuration: ConfigurationInfo {
                path: "/etc/fw-fanctrl/config.json".to_owned(),
                data: config(),
            },
        }
    }

    pub fn snapshot() -> TelemetrySnapshot {
        TelemetrySnapshot {
            state: Some(state()),
            error: None,
            probe: ProbeStatus::Ready,
            fan_rpms: vec![2000, 2200],
            power: PowerState::AcIdle,
        }
    }

    pub fn unavailable_snapshot() -> TelemetrySnapshot {
        TelemetrySnapshot {
            state: None,
            error: Some("fw-fanctrl service is not reachable: socket".to_owned()),
            probe: ProbeStatus::ServiceDown,
            fan_rpms: Vec::new(),
            power: PowerState::Unknown,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_round_trips_preserving_order_and_schema() {
        let json = r#"{
            "$schema": "./config.schema.json",
            "defaultStrategy": "quiet",
            "strategyOnDischarging": "",
            "strategies": {
                "zeta": { "speedCurve": [{ "temp": 0, "speed": 0 }] },
                "alpha": {
                    "fanSpeedUpdateFrequency": 5,
                    "movingAverageInterval": 30,
                    "speedCurve": [{ "temp": 0, "speed": 15 }, { "temp": 85, "speed": 100 }]
                }
            }
        }"#;

        let config: FanctrlConfig = serde_json::from_str(json).unwrap();
        assert_eq!(config.schema.as_deref(), Some("./config.schema.json"));
        assert_eq!(config.default_strategy, "quiet");
        assert_eq!(config.strategy_on_discharging, "");
        let names: Vec<_> = config.strategies.keys().cloned().collect();
        assert_eq!(names, vec!["zeta", "alpha"]);

        let serialized = serde_json::to_string(&config).unwrap();
        let reparsed: FanctrlConfig = serde_json::from_str(&serialized).unwrap();
        assert_eq!(config, reparsed);
    }

    #[test]
    fn strategy_omits_absent_optional_fields() {
        let strategy = Strategy {
            fan_speed_update_frequency: None,
            moving_average_interval: None,
            speed_curve: vec![CurvePoint { temp: 0, speed: 0 }],
        };
        let json = serde_json::to_string(&strategy).unwrap();
        assert!(!json.contains("fanSpeedUpdateFrequency"));
        assert!(!json.contains("movingAverageInterval"));
    }
}
