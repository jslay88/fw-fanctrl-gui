//! fw-fanctrl service integration: client trait, CLI implementation, and JSON parsing.

mod cli;
mod parse;

pub use cli::CliFanctrlClient;
pub use parse::{parse_response, parse_state};

use crate::models::{FanctrlConfig, FanctrlState, ProbeStatus};

/// Errors from talking to the fw-fanctrl service.
#[derive(Debug, Clone, thiserror::Error)]
pub enum FanctrlError {
    #[error("fw-fanctrl is not installed")]
    NotInstalled,
    #[error("installed fw-fanctrl version does not support the JSON API; please upgrade")]
    Unsupported,
    #[error("fw-fanctrl service is not reachable: {0}")]
    ServiceDown(String),
    #[error("fw-fanctrl reported an error: {0}")]
    Service(String),
    #[error("unexpected fw-fanctrl output: {0}")]
    Malformed(String),
    #[error("failed to run fw-fanctrl: {0}")]
    Io(String),
}

/// Abstraction over the fw-fanctrl CLI, mockable for tests.
#[cfg_attr(test, mockall::automock)]
pub trait FanctrlClient: Send + Sync {
    /// Fetches the full live state (`print all`).
    fn state(&self) -> Result<FanctrlState, FanctrlError>;

    /// Switches to the named strategy (`use`).
    fn set_strategy(&self, name: &str) -> Result<(), FanctrlError>;

    /// Resets to the default strategy (`reset`).
    fn reset_strategy(&self) -> Result<(), FanctrlError>;

    /// Pauses fan management (`pause`).
    fn pause(&self) -> Result<(), FanctrlError>;

    /// Resumes fan management (`resume`).
    fn resume(&self) -> Result<(), FanctrlError>;

    /// Replaces the service configuration (`set_config`); the root service
    /// validates and persists it to /etc/fw-fanctrl/config.json.
    fn set_config(&self, config: &FanctrlConfig) -> Result<(), FanctrlError>;

    /// Checks binary presence, JSON API support, and service reachability.
    fn probe(&self) -> ProbeStatus;
}

impl FanctrlError {
    /// Classifies this error as a probe status where possible.
    pub fn probe_status(&self) -> ProbeStatus {
        match self {
            FanctrlError::NotInstalled => ProbeStatus::NotInstalled,
            FanctrlError::Unsupported => ProbeStatus::Unsupported,
            FanctrlError::ServiceDown(_) => ProbeStatus::ServiceDown,
            _ => ProbeStatus::Ready,
        }
    }
}
