//! [`FanctrlClient`] implementation that shells out to the fw-fanctrl CLI.

use std::process::Command;

use super::{parse_response, parse_state, FanctrlClient, FanctrlError};
use crate::models::{FanctrlConfig, FanctrlState, ProbeStatus};

/// Talks to the fw-fanctrl service through its CLI with `--output-format JSON`.
pub struct CliFanctrlClient {
    binary: String,
}

impl CliFanctrlClient {
    pub fn new(binary: impl Into<String>) -> Self {
        Self {
            binary: binary.into(),
        }
    }

    /// Runs the CLI and returns raw stdout, mapping process-level failures.
    fn run(&self, args: &[&str]) -> Result<String, FanctrlError> {
        // AppImages export bundled libs via LD_LIBRARY_PATH (and friends).
        // Inheriting those into the system Python fw-fanctrl install breaks
        // stdlib loading ("No module named 'encodings'") on some hosts.
        let output = Command::new(&self.binary)
            .env_remove("LD_LIBRARY_PATH")
            .env_remove("LD_PRELOAD")
            .env_remove("PYTHONHOME")
            .env_remove("PYTHONPATH")
            .arg("--output-format")
            .arg("JSON")
            .args(args)
            .output()
            .map_err(|e| {
                if e.kind() == std::io::ErrorKind::NotFound {
                    FanctrlError::NotInstalled
                } else {
                    FanctrlError::Io(e.to_string())
                }
            })?;

        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();

        if output.status.success() {
            return Ok(stdout);
        }
        Err(classify_failure(&stdout, &stderr))
    }
}

/// Distinguishes "old CLI without JSON support" and "service unreachable" from
/// generic failures, based on the CLI's stderr/stdout.
fn classify_failure(stdout: &str, stderr: &str) -> FanctrlError {
    let combined = format!("{stdout}\n{stderr}");
    let lower = combined.to_lowercase();

    if lower.contains("--output-format") || lower.contains("invalid choice") {
        return FanctrlError::Unsupported;
    }
    if lower.contains("socket")
        || lower.contains("connection refused")
        || lower.contains("no such file or directory")
    {
        return FanctrlError::ServiceDown(combined.trim().to_owned());
    }
    FanctrlError::Io(combined.trim().to_owned())
}

impl FanctrlClient for CliFanctrlClient {
    fn state(&self) -> Result<FanctrlState, FanctrlError> {
        parse_state(&self.run(&["print", "all"])?)
    }

    fn set_strategy(&self, name: &str) -> Result<(), FanctrlError> {
        parse_response(&self.run(&["use", name])?).map(|_| ())
    }

    fn reset_strategy(&self) -> Result<(), FanctrlError> {
        parse_response(&self.run(&["reset"])?).map(|_| ())
    }

    fn pause(&self) -> Result<(), FanctrlError> {
        parse_response(&self.run(&["pause"])?).map(|_| ())
    }

    fn resume(&self) -> Result<(), FanctrlError> {
        parse_response(&self.run(&["resume"])?).map(|_| ())
    }

    fn set_config(&self, config: &FanctrlConfig) -> Result<(), FanctrlError> {
        let json = serde_json::to_string(config).map_err(|e| FanctrlError::Io(e.to_string()))?;
        parse_response(&self.run(&["set_config", &json])?).map(|_| ())
    }

    fn probe(&self) -> ProbeStatus {
        match self.run(&["print", "active"]) {
            Ok(stdout) => match parse_response(&stdout) {
                Ok(_) | Err(FanctrlError::Service(_)) => ProbeStatus::Ready,
                Err(_) => ProbeStatus::Unsupported,
            },
            Err(e) => e.probe_status(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_binary_maps_to_not_installed() {
        let client = CliFanctrlClient::new("/nonexistent/fw-fanctrl-test-binary");
        let err = client.state().unwrap_err();
        assert!(matches!(err, FanctrlError::NotInstalled));
        assert_eq!(client.probe(), ProbeStatus::NotInstalled);
    }

    #[test]
    fn old_cli_argparse_error_maps_to_unsupported() {
        let err = classify_failure(
            "",
            "fw-fanctrl: error: unrecognized arguments: --output-format JSON",
        );
        assert!(matches!(err, FanctrlError::Unsupported));
    }

    #[test]
    fn socket_errors_map_to_service_down() {
        let err = classify_failure(
            "",
            "[Errno 2] No such file or directory: '/run/fw-fanctrl/.fw-fanctrl.commands.sock'",
        );
        assert!(matches!(err, FanctrlError::ServiceDown(_)));

        let err = classify_failure("", "ConnectionRefusedError: [Errno 111] Connection refused");
        assert!(matches!(err, FanctrlError::ServiceDown(_)));
    }

    #[test]
    fn other_failures_map_to_io() {
        let err = classify_failure("", "something unexpected");
        assert!(matches!(err, FanctrlError::Io(_)));
    }
}
