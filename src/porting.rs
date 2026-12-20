//! Import and export of fan curves as JSON.
//!
//! A single strategy is wrapped in a small envelope; a full export is a plain
//! fw-fanctrl `config.json`. Importing accepts either.

use std::str::FromStr;

use indexmap::IndexMap;
use serde_json::{json, Value};

use crate::config_edit::unique_name;
use crate::curve::{MAX_SPEED, MAX_TEMP};
use crate::models::{CurvePoint, FanctrlConfig, Strategy};

/// Value of `format` that identifies a single-strategy export.
const STRATEGY_FORMAT: &str = "fw-fanctrl-gui/strategy";

/// The validated contents of an imported file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportPayload {
    Strategy { name: String, strategy: Strategy },
    Config(FanctrlConfig),
}

/// A configuration with an imported strategy added, and the name it was given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedStrategy {
    pub config: FanctrlConfig,
    pub name: String,
}

/// Serializes one named strategy.
pub fn export_strategy(name: &str, strategy: &Strategy) -> String {
    let export = json!({ "format": STRATEGY_FORMAT, "name": name, "strategy": strategy });
    format!("{export:#}")
}

/// Serializes the full configuration in the fw-fanctrl `config.json` layout.
pub fn export_config(config: &FanctrlConfig) -> String {
    format!("{:#}", json!(config))
}

/// Parses a strategy export or a full fw-fanctrl configuration, returning a
/// message suitable for showing to the user for anything else.
pub fn parse_import(text: &str) -> Result<ImportPayload, String> {
    let data: Value =
        serde_json::from_str(text).map_err(|_| "The file is not valid JSON.".to_owned())?;
    if !is_container(&data) {
        return Err("The file does not contain a JSON object.".to_owned());
    }

    if data.get("format").and_then(Value::as_str) == Some(STRATEGY_FORMAT) {
        let name = data
            .get("name")
            .and_then(Value::as_str)
            .filter(|name| !name.trim().is_empty())
            .ok_or("The strategy export is missing a name.")?;
        return Ok(ImportPayload::Strategy {
            name: name.to_owned(),
            strategy: parse_strategy(data.get("strategy"), name)?,
        });
    }
    if let (Some(strategies), Some(default)) = (data.get("strategies"), data.get("defaultStrategy"))
    {
        return parse_config(&data, strategies, default).map(ImportPayload::Config);
    }
    Err(
        "Unrecognized file: expected a strategy exported by this app or a fw-fanctrl config.json."
            .to_owned(),
    )
}

/// Adds an imported strategy, renaming it if its name is already in use.
pub fn import_strategy(config: &FanctrlConfig, name: &str, strategy: Strategy) -> ImportedStrategy {
    let name = unique_name(config, name);
    let mut config = config.clone();
    config.strategies.insert(name.clone(), strategy);
    ImportedStrategy { config, name }
}

fn parse_config(
    data: &Value,
    strategies: &Value,
    default: &Value,
) -> Result<FanctrlConfig, String> {
    let default = default
        .as_str()
        .ok_or("The config is missing a defaultStrategy.")?;
    let strategies = strategies
        .as_object()
        .filter(|strategies| !strategies.is_empty())
        .ok_or("The config has no strategies.")?
        .iter()
        .map(|(name, strategy)| Ok((name.clone(), parse_strategy(Some(strategy), name)?)))
        .collect::<Result<IndexMap<_, _>, String>>()?;
    if !strategies.contains_key(default) {
        return Err(format!(
            "Default strategy '{default}' is not in the config."
        ));
    }
    let discharging = data
        .get("strategyOnDischarging")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if !discharging.is_empty() && !strategies.contains_key(discharging) {
        return Err(format!(
            "Discharging strategy '{discharging}' is not in the config."
        ));
    }
    Ok(FanctrlConfig {
        schema: data
            .get("$schema")
            .and_then(Value::as_str)
            .map(str::to_owned),
        default_strategy: default.to_owned(),
        strategy_on_discharging: discharging.to_owned(),
        strategies,
    })
}

fn parse_strategy(data: Option<&Value>, name: &str) -> Result<Strategy, String> {
    let context = format!("strategy '{name}'");
    let data = data
        .filter(|data| is_container(data))
        .ok_or_else(|| format!("Missing strategy data for {context}."))?;
    let speed_curve = parse_curve(data.get("speedCurve"), &context)?;
    let setting = |key: &str| {
        data.get(key)
            .map(|value| parse_setting(value, &format!("{context} {key}")))
            .transpose()
    };
    Ok(Strategy {
        fan_speed_update_frequency: setting("fanSpeedUpdateFrequency")?,
        moving_average_interval: setting("movingAverageInterval")?,
        speed_curve,
    })
}

fn parse_curve(data: Option<&Value>, context: &str) -> Result<Vec<CurvePoint>, String> {
    let points = data
        .and_then(Value::as_array)
        .ok_or_else(|| format!("{context} has no speed curve."))?
        .iter()
        .enumerate()
        .map(|(index, point)| {
            let number = |key: &str| point.get(key).and_then(Value::as_f64);
            number("temp").zip(number("speed")).ok_or_else(|| {
                format!(
                    "{context} curve point {} is missing temp or speed.",
                    index + 1
                )
            })
        })
        .collect::<Result<Vec<_>, _>>()?;

    let in_range = points.iter().all(|(temp, speed)| {
        (0.0..=f64::from(MAX_TEMP)).contains(temp) && (0.0..=f64::from(MAX_SPEED)).contains(speed)
    });
    let ascending = points.windows(2).all(|pair| pair[0].0 < pair[1].0);
    if points.is_empty() || !in_range || !ascending {
        return Err(format!(
            "{context} curve is invalid: temperatures must be strictly ascending and values within 0-100."
        ));
    }

    points
        .into_iter()
        .map(|(temp, speed)| {
            Some(CurvePoint {
                temp: whole(temp)?,
                speed: whole(speed)?,
            })
        })
        .collect::<Option<_>>()
        .ok_or_else(|| {
            format!("{context} curve is invalid: temperatures and speeds must be whole numbers.")
        })
}

fn parse_setting(value: &Value, context: &str) -> Result<u32, String> {
    let number = value
        .as_f64()
        .filter(|&number| number > 0.0)
        .ok_or_else(|| format!("{context} must be a positive number."))?;
    whole(number).ok_or_else(|| {
        format!(
            "{context} must be a whole number no greater than {}.",
            u32::MAX
        )
    })
}

/// Converts a number such as `5` or `5.0`, rejecting fractions and values the
/// target type cannot hold.
fn whole<T: FromStr>(number: f64) -> Option<T> {
    number.to_string().parse().ok()
}

fn is_container(value: &Value) -> bool {
    value.is_object() || value.is_array()
}

#[cfg(test)]
mod tests;
