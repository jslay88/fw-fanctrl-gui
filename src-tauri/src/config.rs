//! Pure validation of fw-fanctrl configurations, applied before `set_config`
//! so users get precise errors instead of a raw service rejection.

use crate::models::FanctrlConfig;

const MAX_TEMP: u8 = 100;
const MAX_SPEED: u8 = 100;

/// Validates a configuration, returning all problems found.
pub fn validate_config(config: &FanctrlConfig) -> Result<(), Vec<String>> {
    let mut errors = Vec::new();

    if config.strategies.is_empty() {
        errors.push("configuration must define at least one strategy".to_owned());
    }

    if config.default_strategy.is_empty() {
        errors.push("defaultStrategy must not be empty".to_owned());
    } else if !config.strategies.contains_key(&config.default_strategy) {
        errors.push(format!(
            "defaultStrategy '{}' is not a defined strategy",
            config.default_strategy
        ));
    }

    if !config.strategy_on_discharging.is_empty()
        && !config
            .strategies
            .contains_key(&config.strategy_on_discharging)
    {
        errors.push(format!(
            "strategyOnDischarging '{}' is not a defined strategy",
            config.strategy_on_discharging
        ));
    }

    for (name, strategy) in &config.strategies {
        if name.trim().is_empty() {
            errors.push("strategy names must not be empty".to_owned());
        }
        validate_curve(name, &strategy.speed_curve, &mut errors);
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

fn validate_curve(name: &str, curve: &[crate::models::CurvePoint], errors: &mut Vec<String>) {
    if curve.is_empty() {
        errors.push(format!("strategy '{name}': speedCurve must not be empty"));
        return;
    }

    for point in curve {
        if point.temp > MAX_TEMP {
            errors.push(format!(
                "strategy '{name}': temperature {} exceeds {MAX_TEMP}",
                point.temp
            ));
        }
        if point.speed > MAX_SPEED {
            errors.push(format!(
                "strategy '{name}': speed {} exceeds {MAX_SPEED}",
                point.speed
            ));
        }
    }

    for pair in curve.windows(2) {
        if pair[1].temp <= pair[0].temp {
            errors.push(format!(
                "strategy '{name}': curve temperatures must be strictly ascending ({} then {})",
                pair[0].temp, pair[1].temp
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{CurvePoint, Strategy};
    use indexmap::IndexMap;

    fn strategy(curve: &[(u8, u8)]) -> Strategy {
        Strategy {
            fan_speed_update_frequency: Some(5),
            moving_average_interval: Some(30),
            speed_curve: curve
                .iter()
                .map(|&(temp, speed)| CurvePoint { temp, speed })
                .collect(),
        }
    }

    fn config(strategies: &[(&str, Strategy)], default: &str, discharging: &str) -> FanctrlConfig {
        FanctrlConfig {
            schema: None,
            default_strategy: default.to_owned(),
            strategy_on_discharging: discharging.to_owned(),
            strategies: strategies
                .iter()
                .map(|(name, s)| ((*name).to_owned(), s.clone()))
                .collect::<IndexMap<_, _>>(),
        }
    }

    #[test]
    fn accepts_valid_config() {
        let cfg = config(
            &[("quiet", strategy(&[(0, 0), (60, 20), (85, 100)]))],
            "quiet",
            "",
        );
        assert!(validate_config(&cfg).is_ok());
    }

    #[test]
    fn rejects_empty_strategies() {
        let cfg = config(&[], "quiet", "");
        let errors = validate_config(&cfg).unwrap_err();
        assert!(errors.iter().any(|e| e.contains("at least one strategy")));
    }

    #[test]
    fn rejects_unknown_default_strategy() {
        let cfg = config(&[("quiet", strategy(&[(0, 0)]))], "missing", "");
        let errors = validate_config(&cfg).unwrap_err();
        assert!(errors
            .iter()
            .any(|e| e.contains("defaultStrategy 'missing'")));
    }

    #[test]
    fn rejects_empty_default_strategy() {
        let cfg = config(&[("quiet", strategy(&[(0, 0)]))], "", "");
        let errors = validate_config(&cfg).unwrap_err();
        assert!(errors.iter().any(|e| e.contains("must not be empty")));
    }

    #[test]
    fn rejects_unknown_discharging_strategy() {
        let cfg = config(&[("quiet", strategy(&[(0, 0)]))], "quiet", "missing");
        let errors = validate_config(&cfg).unwrap_err();
        assert!(errors
            .iter()
            .any(|e| e.contains("strategyOnDischarging 'missing'")));
    }

    #[test]
    fn allows_empty_discharging_strategy() {
        let cfg = config(&[("quiet", strategy(&[(0, 0)]))], "quiet", "");
        assert!(validate_config(&cfg).is_ok());
    }

    #[test]
    fn rejects_empty_curve() {
        let cfg = config(&[("quiet", strategy(&[]))], "quiet", "");
        let errors = validate_config(&cfg).unwrap_err();
        assert!(errors.iter().any(|e| e.contains("must not be empty")));
    }

    #[test]
    fn rejects_non_ascending_temperatures() {
        let cfg = config(
            &[("quiet", strategy(&[(0, 0), (50, 20), (50, 30)]))],
            "quiet",
            "",
        );
        let errors = validate_config(&cfg).unwrap_err();
        assert!(errors.iter().any(|e| e.contains("strictly ascending")));
    }

    #[test]
    fn rejects_out_of_range_values() {
        let cfg = config(&[("quiet", strategy(&[(0, 120), (101, 50)]))], "quiet", "");
        let errors = validate_config(&cfg).unwrap_err();
        assert!(errors.iter().any(|e| e.contains("speed 120")));
        assert!(errors.iter().any(|e| e.contains("temperature 101")));
    }

    #[test]
    fn rejects_blank_strategy_name() {
        let cfg = config(
            &[("  ", strategy(&[(0, 0)])), ("q", strategy(&[(0, 0)]))],
            "q",
            "",
        );
        let errors = validate_config(&cfg).unwrap_err();
        assert!(errors.iter().any(|e| e.contains("names must not be empty")));
    }
}
