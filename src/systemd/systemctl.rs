//! [`SystemdClient`] implementation shelling out to `systemctl`.

use std::process::Command;

use super::{SystemdClient, SystemdError, UnitAction};
use crate::models::ServiceStatus;

const UNIT: &str = "fw-fanctrl.service";

/// Controls the fw-fanctrl unit through the `systemctl` binary.
pub struct SystemctlClient;

/// Runs `systemctl <args>` and returns trimmed stdout regardless of exit code;
/// `is-active`/`is-enabled` exit non-zero for inactive/disabled units by design.
fn query(args: &[&str]) -> Result<String, SystemdError> {
    let output = Command::new("systemctl")
        .args(args)
        .output()
        .map_err(|e| SystemdError::Io(e.to_string()))?;
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

impl SystemdClient for SystemctlClient {
    fn status(&self) -> Result<ServiceStatus, SystemdError> {
        let active_state = query(&["is-active", UNIT])?;
        let enabled_state = query(&["is-enabled", UNIT])?;
        Ok(ServiceStatus {
            active_state: if active_state.is_empty() {
                "unknown".to_owned()
            } else {
                active_state
            },
            enabled_state: if enabled_state.is_empty() {
                "unknown".to_owned()
            } else {
                enabled_state
            },
        })
    }

    fn action(&self, action: UnitAction) -> Result<(), SystemdError> {
        let output = Command::new("systemctl")
            .arg(action.as_str())
            .arg(UNIT)
            .output()
            .map_err(|e| SystemdError::Io(e.to_string()))?;

        if output.status.success() {
            Ok(())
        } else {
            Err(SystemdError::ActionFailed {
                action: action.as_str().to_owned(),
                message: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
            })
        }
    }
}
