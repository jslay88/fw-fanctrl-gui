//! systemd unit control for the fw-fanctrl service.
//!
//! Actions run plain `systemctl` (no sudo): in a desktop session, systemd's
//! polkit integration shows a native authentication dialog when needed.

mod systemctl;

pub use systemctl::SystemctlClient;

use serde::{Deserialize, Serialize};

use crate::models::ServiceStatus;

/// A privileged operation on the fw-fanctrl systemd unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UnitAction {
    Start,
    Stop,
    Restart,
    Enable,
    Disable,
}

impl UnitAction {
    pub fn as_str(self) -> &'static str {
        match self {
            UnitAction::Start => "start",
            UnitAction::Stop => "stop",
            UnitAction::Restart => "restart",
            UnitAction::Enable => "enable",
            UnitAction::Disable => "disable",
        }
    }
}

/// Errors from systemd unit operations.
#[derive(Debug, Clone, thiserror::Error)]
pub enum SystemdError {
    #[error("systemctl {action} failed: {message}")]
    ActionFailed { action: String, message: String },
    #[error("failed to run systemctl: {0}")]
    Io(String),
}

/// Abstraction over systemctl, mockable for tests.
#[cfg_attr(test, mockall::automock)]
pub trait SystemdClient: Send + Sync {
    /// Reads the unit's active and enabled state.
    fn status(&self) -> Result<ServiceStatus, SystemdError>;

    /// Performs a unit action; may block on a polkit authentication dialog.
    fn action(&self, action: UnitAction) -> Result<(), SystemdError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_action_serializes_lowercase() {
        assert_eq!(
            serde_json::to_string(&UnitAction::Enable).unwrap(),
            "\"enable\""
        );
        let parsed: UnitAction = serde_json::from_str("\"stop\"").unwrap();
        assert_eq!(parsed, UnitAction::Stop);
        assert_eq!(UnitAction::Restart.as_str(), "restart");
    }
}
