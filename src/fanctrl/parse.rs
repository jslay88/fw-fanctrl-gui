//! Pure parsing of fw-fanctrl JSON CLI output.

use serde_json::Value;

use super::FanctrlError;
use crate::models::FanctrlState;

/// Parses a fw-fanctrl JSON response envelope, returning the payload on success
/// and mapping `{"status": "error"}` responses to [`FanctrlError::Service`].
pub fn parse_response(stdout: &str) -> Result<Value, FanctrlError> {
    let value: Value = serde_json::from_str(stdout.trim())
        .map_err(|e| FanctrlError::Malformed(format!("{e}: {}", truncate(stdout))))?;

    match value.get("status").and_then(Value::as_str) {
        Some("success") => Ok(value),
        Some("error") => {
            let reason = value
                .get("reason")
                .and_then(Value::as_str)
                .unwrap_or("unknown error")
                .to_owned();
            Err(FanctrlError::Service(reason))
        }
        _ => Err(FanctrlError::Malformed(format!(
            "missing status field: {}",
            truncate(stdout)
        ))),
    }
}

/// Parses the output of `print all` into a [`FanctrlState`].
pub fn parse_state(stdout: &str) -> Result<FanctrlState, FanctrlError> {
    let value = parse_response(stdout)?;
    serde_json::from_value(value).map_err(|e| FanctrlError::Malformed(e.to_string()))
}

fn truncate(s: &str) -> String {
    const MAX: usize = 200;
    let trimmed = s.trim();
    if trimmed.len() <= MAX {
        trimmed.to_owned()
    } else {
        format!("{}...", &trimmed[..MAX])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Captured from a real `fw-fanctrl --output-format JSON print all` run.
    const PRINT_ALL: &str = r#"{"status": "success", "strategy": "quiet", "default": true,
        "speed": 0, "temperature": 52.0, "movingAverageTemperature": 51.43,
        "effectiveTemperature": 51.43, "active": true,
        "configuration": {"path": "/etc/fw-fanctrl/config.json", "data": {
            "$schema": "./config.schema.json",
            "defaultStrategy": "quiet",
            "strategyOnDischarging": "quiet",
            "strategies": {
                "quiet": {"fanSpeedUpdateFrequency": 3, "movingAverageInterval": 30,
                    "speedCurve": [{"temp": 0, "speed": 0}, {"temp": 82, "speed": 100}]}
            }}}}"#;

    #[test]
    fn parses_print_all_state() {
        let state = parse_state(PRINT_ALL).unwrap();
        assert_eq!(state.strategy, "quiet");
        assert!(state.is_default);
        assert!(state.active);
        assert!((state.temperature - 52.0).abs() < f64::EPSILON);
        assert_eq!(state.configuration.path, "/etc/fw-fanctrl/config.json");
        assert_eq!(state.configuration.data.default_strategy, "quiet");
        assert_eq!(state.configuration.data.strategies.len(), 1);
    }

    #[test]
    fn maps_error_status_to_service_error() {
        let out = r#"{"status": "error", "reason": "The specified strategy is invalid: x"}"#;
        let err = parse_response(out).unwrap_err();
        assert!(matches!(err, FanctrlError::Service(reason) if reason.contains("invalid")));
    }

    #[test]
    fn error_without_reason_still_maps_to_service_error() {
        let err = parse_response(r#"{"status": "error"}"#).unwrap_err();
        assert!(matches!(err, FanctrlError::Service(reason) if reason == "unknown error"));
    }

    #[test]
    fn rejects_non_json_output() {
        let err = parse_response("usage: fw-fanctrl ...").unwrap_err();
        assert!(matches!(err, FanctrlError::Malformed(_)));
    }

    #[test]
    fn rejects_json_without_status() {
        let err = parse_response(r#"{"strategy": "quiet"}"#).unwrap_err();
        assert!(matches!(err, FanctrlError::Malformed(msg) if msg.contains("missing status")));
    }

    #[test]
    fn accepts_simple_acknowledgements() {
        let value = parse_response(r#"{"status": "success"}"#).unwrap();
        assert_eq!(value["status"], "success");
    }

    #[test]
    fn malformed_output_is_truncated_in_error() {
        let long = "x".repeat(500);
        let err = parse_response(&long).unwrap_err();
        let FanctrlError::Malformed(msg) = err else {
            panic!("expected malformed error");
        };
        assert!(msg.len() < 300);
        assert!(msg.ends_with("..."));
    }
}
