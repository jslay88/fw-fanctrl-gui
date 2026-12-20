//! The pickers and number fields of the settings page.

use gpui_kit::{prelude::*, App, Entity, SharedString, Window};

use crate::models::FanctrlConfig;
use crate::settings::{AppSettings, ThemePreference, MAX_POLL_INTERVAL_MS, MIN_POLL_INTERVAL_MS};
use crate::ui::controls::{NumberField, Picker};

pub const THEMES: [(ThemePreference, &str); 3] = [
    (ThemePreference::System, "Follow system"),
    (ThemePreference::Light, "Light"),
    (ThemePreference::Dark, "Dark"),
];

pub struct Controls {
    pub theme: Entity<Picker>,
    pub default_strategy: Entity<Picker>,
    pub battery_strategy: Entity<Picker>,
    pub charging_strategy: Entity<Picker>,
    pub charged_percent: Entity<NumberField>,
    pub poll_interval: Entity<NumberField>,
}

impl Controls {
    /// The pickers stay empty until the first [`Self::sync`].
    pub fn new(settings: &AppSettings, window: &mut Window, cx: &mut App) -> Self {
        let mut picker = |id, label| cx.new(|cx| Picker::new(id, label, window, cx));
        let theme = picker("theme", "Theme");
        let default_strategy = picker("default-strategy", "Default strategy");
        let battery_strategy = picker("battery-strategy", "Strategy on battery");
        let charging_strategy = picker("charging-strategy", "Strategy while charging");
        let mut number = |id, label, range, step, value| {
            cx.new(|cx| NumberField::new(id, label, range, step, Some(value), window, cx))
        };
        let charged_percent = number(
            "charged-percent",
            "Charged percentage",
            1..=99,
            1,
            settings.charged_threshold_percent.into(),
        );
        let poll_interval = number(
            "poll-interval",
            "Poll interval (ms)",
            millis(MIN_POLL_INTERVAL_MS)..=millis(MAX_POLL_INTERVAL_MS),
            100,
            millis(settings.poll_interval_ms),
        );
        Self {
            theme,
            default_strategy,
            battery_strategy,
            charging_strategy,
            charged_percent,
            poll_interval,
        }
    }

    /// Shows the given state. Without a `config` the roles stored in it cannot
    /// be assigned.
    pub fn sync(
        &self,
        settings: &AppSettings,
        config: Option<&FanctrlConfig>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let default = config.map_or("", |config| &config.default_strategy);
        let battery = config.map_or("", |config| &config.strategy_on_discharging);
        let strategies: Vec<(SharedString, SharedString)> = config
            .into_iter()
            .flat_map(|config| config.strategies.keys())
            .map(|name| (name.clone().into(), name.clone().into()))
            .collect();
        let mut optional = vec![("".into(), "Off (use default)".into())];
        optional.extend(strategies.iter().cloned());

        self.theme.update(cx, |picker, cx| {
            let selected = THEMES
                .into_iter()
                .find(|(theme, _)| *theme == settings.theme)
                .map_or("", |(_, label)| label);
            let options = THEMES.map(|(_, label)| (label.into(), label.into()));
            picker.set_options(options.into(), selected, window, cx);
        });
        self.default_strategy.update(cx, |picker, cx| {
            picker.set_options(strategies, default, window, cx);
            picker.set_disabled(config.is_none(), cx);
        });
        self.battery_strategy.update(cx, |picker, cx| {
            picker.set_options(optional.clone(), battery, window, cx);
            picker.set_disabled(config.is_none(), cx);
        });
        let charging = &settings.charging_strategy;
        // Someone else may have removed it; a blank picker would hide that.
        if config.is_some_and(|config| !config.strategies.contains_key(charging))
            && !charging.is_empty()
        {
            optional.push((charging.into(), format!("{charging} (missing)").into()));
        }
        self.charging_strategy.update(cx, |picker, cx| {
            picker.set_options(optional, &settings.charging_strategy, window, cx);
        });
        self.charged_percent.update(cx, |field, cx| {
            field.set_value(Some(settings.charged_threshold_percent.into()), window, cx);
            field.set_disabled(!settings.charged_threshold_enabled, cx);
        });
        self.poll_interval.update(cx, |field, cx| {
            field.set_value(Some(millis(settings.poll_interval_ms)), window, cx);
        });
    }
}

fn millis(interval: u64) -> u32 {
    u32::try_from(interval).unwrap_or(u32::MAX)
}
