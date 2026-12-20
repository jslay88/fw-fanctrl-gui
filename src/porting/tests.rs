use super::*;
use crate::models::fixtures::{config, strategy};

fn error(text: &str) -> String {
    parse_import(text).unwrap_err()
}

/// The error for a strategy export named `bad` with the given contents.
fn strategy_error(strategy: &Value) -> String {
    error(&json!({ "format": STRATEGY_FORMAT, "name": "bad", "strategy": strategy }).to_string())
}

/// The error for a config holding one strategy, `lazy`.
fn config_error(default: &str, discharging: &str) -> String {
    let config = json!({
        "defaultStrategy": default,
        "strategyOnDischarging": discharging,
        "strategies": { "lazy": { "speedCurve": [{ "temp": 0, "speed": 0 }] } },
    });
    error(&config.to_string())
}

#[test]
fn a_strategy_round_trips() {
    let strategy = strategy(&[(0, 0), (85, 100)]);
    assert_eq!(
        parse_import(&export_strategy("cool", &strategy)),
        Ok(ImportPayload::Strategy {
            name: "cool".to_owned(),
            strategy
        })
    );
}

#[test]
fn a_config_round_trips_with_order_schema_and_roles() {
    let mut config = config();
    config.schema = Some("./config.schema.json".to_owned());
    config.strategy_on_discharging = "agile".to_owned();
    let Ok(ImportPayload::Config(imported)) = parse_import(&export_config(&config)) else {
        panic!("expected a config");
    };
    assert_eq!(imported, config);
    assert!(imported.strategies.keys().eq(config.strategies.keys()));
}

#[test]
fn strategy_exports_have_a_stable_layout() {
    assert_eq!(
        export_strategy("cool \"é\"", &strategy(&[(0, 15)])),
        r#"{
  "format": "fw-fanctrl-gui/strategy",
  "name": "cool \"é\"",
  "strategy": {
    "fanSpeedUpdateFrequency": 5,
    "movingAverageInterval": 30,
    "speedCurve": [
      {
        "temp": 0,
        "speed": 15
      }
    ]
  }
}"#
    );
}

#[test]
fn config_exports_match_the_service_layout() {
    let mut config = config();
    config.schema = Some("./config.schema.json".to_owned());
    config.strategies.truncate(1);
    config.strategies["quiet"] = Strategy {
        fan_speed_update_frequency: None,
        moving_average_interval: None,
        speed_curve: vec![CurvePoint { temp: 0, speed: 0 }],
    };
    assert_eq!(
        export_config(&config),
        r#"{
  "$schema": "./config.schema.json",
  "defaultStrategy": "quiet",
  "strategyOnDischarging": "",
  "strategies": {
    "quiet": {
      "speedCurve": [
        {
          "temp": 0,
          "speed": 0
        }
      ]
    }
  }
}"#
    );
}

#[test]
fn every_bundled_curve_imports() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/curves");
    let mut imported = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|extension| extension != "json") {
            continue;
        }
        let payload = parse_import(&std::fs::read_to_string(&path).unwrap());
        assert!(
            matches!(payload, Ok(ImportPayload::Strategy { .. })),
            "{}: {payload:?}",
            path.display()
        );
        imported += 1;
    }
    assert!(imported > 0);
}

#[test]
fn a_minimal_service_config_imports() {
    let text = r#"{
        "defaultStrategy": "lazy",
        "strategies": { "lazy": { "speedCurve": [{ "temp": 0.0, "speed": 1e1 }] } }
    }"#;
    let Ok(ImportPayload::Config(config)) = parse_import(text) else {
        panic!("expected a config");
    };
    assert_eq!(config.strategy_on_discharging, "");
    assert_eq!(
        config.strategies["lazy"],
        Strategy {
            fan_speed_update_frequency: None,
            moving_average_interval: None,
            speed_curve: vec![CurvePoint { temp: 0, speed: 10 }],
        }
    );
}

#[test]
fn rejects_files_of_another_kind() {
    assert_eq!(error("not json"), "The file is not valid JSON.");
    assert_eq!(error("42"), "The file does not contain a JSON object.");
    for text in [r#"{"foo": 1}"#, "[]", r#"{"strategies": {}}"#] {
        assert_eq!(
            error(text),
            "Unrecognized file: expected a strategy exported by this app or a fw-fanctrl config.json."
        );
    }
}

#[test]
fn rejects_a_strategy_without_a_name_or_data() {
    for name in [Value::Null, json!(" ")] {
        assert_eq!(
            error(&json!({ "format": STRATEGY_FORMAT, "name": name }).to_string()),
            "The strategy export is missing a name."
        );
    }
    assert_eq!(
        strategy_error(&Value::Null),
        "Missing strategy data for strategy 'bad'."
    );
    assert_eq!(
        strategy_error(&json!({})),
        "strategy 'bad' has no speed curve."
    );
}

#[test]
fn rejects_invalid_curves() {
    for curve in [
        json!([]),
        json!([{ "temp": 50, "speed": 0 }, { "temp": 40, "speed": 100 }]),
        json!([{ "temp": 50, "speed": 0 }, { "temp": 50, "speed": 100 }]),
        json!([{ "temp": 120, "speed": 10 }]),
        json!([{ "temp": 10, "speed": 1000 }]),
        json!([{ "temp": -1, "speed": 10 }]),
    ] {
        assert_eq!(
            strategy_error(&json!({ "speedCurve": curve })),
            "strategy 'bad' curve is invalid: temperatures must be strictly ascending and values within 0-100."
        );
    }
    assert_eq!(
        strategy_error(&json!({ "speedCurve": [{ "temp": 10.5, "speed": 10 }] })),
        "strategy 'bad' curve is invalid: temperatures and speeds must be whole numbers."
    );
}

#[test]
fn rejects_curve_points_with_missing_fields() {
    let curve = json!([{ "temp": 0, "speed": 0 }, { "temp": 50 }]);
    assert_eq!(
        strategy_error(&json!({ "speedCurve": curve })),
        "strategy 'bad' curve point 2 is missing temp or speed."
    );
}

#[test]
fn rejects_unusable_settings() {
    let curve = json!([{ "temp": 0, "speed": 0 }]);
    for value in [json!(0), json!(-5), json!("5"), Value::Null] {
        assert_eq!(
            strategy_error(&json!({ "fanSpeedUpdateFrequency": value, "speedCurve": curve })),
            "strategy 'bad' fanSpeedUpdateFrequency must be a positive number."
        );
    }
    for value in [json!(2.5), json!(5_000_000_000_u64)] {
        assert_eq!(
            strategy_error(&json!({ "movingAverageInterval": value, "speedCurve": curve })),
            "strategy 'bad' movingAverageInterval must be a whole number no greater than 4294967295."
        );
    }
}

#[test]
fn rejects_configs_with_missing_strategies() {
    assert_eq!(
        config_error("gone", ""),
        "Default strategy 'gone' is not in the config."
    );
    assert_eq!(
        config_error("lazy", "gone"),
        "Discharging strategy 'gone' is not in the config."
    );
    assert_eq!(
        error(r#"{"defaultStrategy": "a", "strategies": {}}"#),
        "The config has no strategies."
    );
    assert_eq!(
        error(r#"{"defaultStrategy": 1, "strategies": {}}"#),
        "The config is missing a defaultStrategy."
    );
}

#[test]
fn an_imported_strategy_keeps_a_free_name() {
    let strategy = strategy(&[(0, 5)]);
    let imported = import_strategy(&config(), "cool", strategy.clone());
    assert_eq!(imported.name, "cool");
    assert_eq!(imported.config.strategies["cool"], strategy);
}

#[test]
fn an_imported_strategy_never_overwrites() {
    let strategy = strategy(&[(0, 5)]);
    let imported = import_strategy(&config(), "quiet", strategy.clone());
    assert_eq!(imported.name, "quiet-2");
    assert_eq!(
        imported.config.strategies["quiet"],
        config().strategies["quiet"]
    );
    assert_eq!(imported.config.strategies["quiet-2"], strategy);
}
