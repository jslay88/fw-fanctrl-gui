//! Pure edits of the fw-fanctrl configuration.
//!
//! Every edit returns a new configuration; invalid ones return a message
//! suitable for showing to the user.

use crate::models::{CurvePoint, FanctrlConfig, Strategy};

const STARTER_CURVE: [CurvePoint; 5] = [
    CurvePoint { temp: 0, speed: 0 },
    CurvePoint {
        temp: 50,
        speed: 10,
    },
    CurvePoint {
        temp: 65,
        speed: 25,
    },
    CurvePoint {
        temp: 75,
        speed: 50,
    },
    CurvePoint {
        temp: 85,
        speed: 100,
    },
];

/// Returns `base`, with a numeric suffix if a strategy already has that name.
pub fn unique_name(config: &FanctrlConfig, base: &str) -> String {
    let mut name = base.to_owned();
    let mut suffix = 2;
    while config.strategies.contains_key(&name) {
        name = format!("{base}-{suffix}");
        suffix += 1;
    }
    name
}

/// Adds a strategy with a sensible starter curve.
pub fn add_strategy(config: &FanctrlConfig, name: &str) -> Result<FanctrlConfig, String> {
    let strategy = Strategy {
        fan_speed_update_frequency: Some(5),
        moving_average_interval: Some(30),
        speed_curve: STARTER_CURVE.to_vec(),
    };
    insert_new(config, name, strategy)
}

/// Copies an existing strategy under a new name.
pub fn duplicate_strategy(
    config: &FanctrlConfig,
    source: &str,
    name: &str,
) -> Result<FanctrlConfig, String> {
    let strategy = existing(config, source)?.clone();
    insert_new(config, name, strategy)
}

/// Renames a strategy in place, along with the default and discharging roles
/// that refer to it.
pub fn rename_strategy(
    config: &FanctrlConfig,
    from: &str,
    to: &str,
) -> Result<FanctrlConfig, String> {
    existing(config, from)?;
    if from == to {
        return Ok(config.clone());
    }
    ensure_available(config, to)?;

    let renamed = |name: &String| if name == from { to } else { name }.to_owned();
    Ok(FanctrlConfig {
        schema: config.schema.clone(),
        default_strategy: renamed(&config.default_strategy),
        strategy_on_discharging: renamed(&config.strategy_on_discharging),
        strategies: config
            .strategies
            .iter()
            .map(|(name, strategy)| (renamed(name), strategy.clone()))
            .collect(),
    })
}

/// Deletes a strategy, unless it is the last one or has a role.
pub fn delete_strategy(config: &FanctrlConfig, name: &str) -> Result<FanctrlConfig, String> {
    existing(config, name)?;
    if config.default_strategy == name {
        return Err(format!(
            "Cannot delete '{name}': it is the default strategy"
        ));
    }
    if config.strategy_on_discharging == name {
        return Err(format!(
            "Cannot delete '{name}': it is the discharging strategy"
        ));
    }
    if config.strategies.len() <= 1 {
        return Err("Cannot delete the last strategy".to_owned());
    }
    let mut next = config.clone();
    next.strategies.shift_remove(name);
    Ok(next)
}

/// Replaces the contents of a strategy. An unknown name changes nothing.
pub fn update_strategy(config: &FanctrlConfig, name: &str, strategy: Strategy) -> FanctrlConfig {
    let mut next = config.clone();
    if let Some(current) = next.strategies.get_mut(name) {
        *current = strategy;
    }
    next
}

/// Sets the default strategy.
pub fn set_default_strategy(config: &FanctrlConfig, name: &str) -> Result<FanctrlConfig, String> {
    existing(config, name)?;
    Ok(FanctrlConfig {
        default_strategy: name.to_owned(),
        ..config.clone()
    })
}

/// Sets the strategy used on battery; an empty name clears it.
pub fn set_discharging_strategy(
    config: &FanctrlConfig,
    name: &str,
) -> Result<FanctrlConfig, String> {
    if !name.is_empty() {
        existing(config, name)?;
    }
    Ok(FanctrlConfig {
        strategy_on_discharging: name.to_owned(),
        ..config.clone()
    })
}

fn insert_new(
    config: &FanctrlConfig,
    name: &str,
    strategy: Strategy,
) -> Result<FanctrlConfig, String> {
    ensure_available(config, name)?;
    let mut next = config.clone();
    next.strategies.insert(name.to_owned(), strategy);
    Ok(next)
}

fn existing<'a>(config: &'a FanctrlConfig, name: &str) -> Result<&'a Strategy, String> {
    config
        .strategies
        .get(name)
        .ok_or_else(|| format!("Strategy '{name}' does not exist"))
}

fn ensure_available(config: &FanctrlConfig, name: &str) -> Result<(), String> {
    if name.trim().is_empty() {
        return Err("Strategy name must not be empty".to_owned());
    }
    if config.strategies.contains_key(name) {
        return Err(format!("Strategy '{name}' already exists"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::fixtures::{config, strategy};

    /// The shared fixture with `agile` as the discharging strategy.
    fn with_roles() -> FanctrlConfig {
        set_discharging_strategy(&config(), "agile").unwrap()
    }

    fn names(config: &FanctrlConfig) -> Vec<&str> {
        config.strategies.keys().map(String::as_str).collect()
    }

    fn error(result: Result<FanctrlConfig, String>) -> String {
        result.unwrap_err()
    }

    #[test]
    fn unique_name_appends_the_first_free_suffix() {
        assert_eq!(unique_name(&config(), "medium"), "medium");
        assert_eq!(unique_name(&config(), "quiet"), "quiet-2");
        let taken = add_strategy(&config(), "quiet-2").unwrap();
        assert_eq!(unique_name(&taken, "quiet"), "quiet-3");
    }

    #[test]
    fn add_appends_a_starter_curve() {
        let next = add_strategy(&config(), "custom").unwrap();
        assert_eq!(names(&next), ["quiet", "balanced", "agile", "custom"]);
        assert_eq!(
            next.strategies["custom"],
            strategy(&[(0, 0), (50, 10), (65, 25), (75, 50), (85, 100)])
        );
    }

    #[test]
    fn add_rejects_duplicate_and_blank_names() {
        assert_eq!(
            error(add_strategy(&config(), "quiet")),
            "Strategy 'quiet' already exists"
        );
        assert_eq!(
            error(add_strategy(&config(), "  ")),
            "Strategy name must not be empty"
        );
    }

    #[test]
    fn duplicate_copies_the_source() {
        let next = duplicate_strategy(&config(), "quiet", "quiet-copy").unwrap();
        assert_eq!(next.strategies["quiet-copy"], config().strategies["quiet"]);
        assert_eq!(names(&next), ["quiet", "balanced", "agile", "quiet-copy"]);
    }

    #[test]
    fn duplicate_rejects_a_missing_source_or_taken_name() {
        assert_eq!(
            error(duplicate_strategy(&config(), "nope", "copy")),
            "Strategy 'nope' does not exist"
        );
        assert_eq!(
            error(duplicate_strategy(&config(), "quiet", "agile")),
            "Strategy 'agile' already exists"
        );
    }

    #[test]
    fn rename_keeps_order_and_updates_roles() {
        let next = rename_strategy(&with_roles(), "quiet", "silent").unwrap();
        assert_eq!(names(&next), ["silent", "balanced", "agile"]);
        assert_eq!(next.default_strategy, "silent");
        assert_eq!(next.strategy_on_discharging, "agile");

        let next = rename_strategy(&with_roles(), "agile", "battery").unwrap();
        assert_eq!(names(&next), ["quiet", "balanced", "battery"]);
        assert_eq!(next.default_strategy, "quiet");
        assert_eq!(next.strategy_on_discharging, "battery");
    }

    #[test]
    fn rename_to_the_same_name_changes_nothing() {
        assert_eq!(
            rename_strategy(&config(), "quiet", "quiet").unwrap(),
            config()
        );
    }

    #[test]
    fn rename_rejects_collisions_blanks_and_unknown_names() {
        assert_eq!(
            error(rename_strategy(&config(), "quiet", "agile")),
            "Strategy 'agile' already exists"
        );
        assert_eq!(
            error(rename_strategy(&config(), "quiet", "")),
            "Strategy name must not be empty"
        );
        assert_eq!(
            error(rename_strategy(&config(), "nope", "nope")),
            "Strategy 'nope' does not exist"
        );
    }

    #[test]
    fn delete_removes_an_unused_strategy() {
        let next = delete_strategy(&with_roles(), "balanced").unwrap();
        assert_eq!(names(&next), ["quiet", "agile"]);
    }

    #[test]
    fn delete_refuses_strategies_with_a_role() {
        assert_eq!(
            error(delete_strategy(&with_roles(), "quiet")),
            "Cannot delete 'quiet': it is the default strategy"
        );
        assert_eq!(
            error(delete_strategy(&with_roles(), "agile")),
            "Cannot delete 'agile': it is the discharging strategy"
        );
        assert_eq!(
            error(delete_strategy(&config(), "nope")),
            "Strategy 'nope' does not exist"
        );
    }

    #[test]
    fn delete_refuses_the_last_strategy() {
        let mut only = config();
        only.strategies.truncate(1);
        only.default_strategy = "gone".to_owned();
        assert_eq!(
            error(delete_strategy(&only, "quiet")),
            "Cannot delete the last strategy"
        );
    }

    #[test]
    fn update_replaces_contents_in_place() {
        let next = update_strategy(&config(), "quiet", strategy(&[(10, 20)]));
        assert_eq!(next.strategies["quiet"], strategy(&[(10, 20)]));
        assert_eq!(names(&next), names(&config()));
        assert_eq!(
            update_strategy(&config(), "nope", strategy(&[(10, 20)])),
            config()
        );
    }

    #[test]
    fn roles_can_be_set_and_discharging_cleared() {
        assert_eq!(
            set_default_strategy(&config(), "agile")
                .unwrap()
                .default_strategy,
            "agile"
        );
        assert_eq!(with_roles().strategy_on_discharging, "agile");
        assert_eq!(
            set_discharging_strategy(&with_roles(), "").unwrap(),
            config()
        );
    }

    #[test]
    fn roles_reject_unknown_strategies() {
        for result in [
            set_default_strategy(&config(), "nope"),
            set_discharging_strategy(&config(), "nope"),
        ] {
            assert_eq!(error(result), "Strategy 'nope' does not exist");
        }
    }
}
