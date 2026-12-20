//! The curve editor's working copy of the configuration.

mod renames;

use crate::config_edit as edit;
use crate::ipc::SavedDraft;
use crate::models::{CurvePoint, FanctrlConfig, Strategy};
use crate::porting::{import_strategy, ImportPayload};
use renames::Renames;

/// Unsaved edits on top of the configuration the service runs.
///
/// Feed every configuration the service reports to [`Draft::sync`]. The draft
/// follows the service until the user edits it; from then on the edits stay
/// until they are applied or reverted.
pub struct Draft {
    config: FanctrlConfig,
    selected: String,
    /// The service configuration the edits are based on.
    baseline: FanctrlConfig,
    /// What the service runs, as far as known.
    service: FanctrlConfig,
    /// Sent to the service, which has not answered yet.
    applying: Option<(FanctrlConfig, Renames)>,
    /// Edits of the names in `baseline`. Roles kept outside the configuration
    /// refer to strategies by name and have to follow them.
    renames: Renames,
    /// Renames that reached the service; see [`Self::take_applied_rename`].
    applied: Vec<Renames>,
    /// Configurations an apply has replaced. Telemetry gathered before the
    /// apply can still arrive after it, so reports of these are out of date
    /// until the service reports anything else.
    replaced: Vec<FanctrlConfig>,
}

impl Draft {
    pub fn new(service: FanctrlConfig) -> Self {
        let selected = initial_selection(&service);
        Self {
            config: service.clone(),
            selected,
            baseline: service.clone(),
            service,
            applying: None,
            renames: Renames::default(),
            applied: Vec::new(),
            replaced: Vec::new(),
        }
    }

    /// Resumes edits saved by an earlier window on top of what the service
    /// runs now.
    pub fn resume(saved: SavedDraft, service: &FanctrlConfig) -> Self {
        let mut draft = Self {
            config: saved.config,
            selected: saved.selected,
            renames: Renames(saved.renames),
            ..Self::new(saved.baseline)
        };
        draft.sync(service);
        draft
    }

    /// The edits to keep in case the window closes; `None` if there are none.
    pub fn unsaved(&self) -> Option<SavedDraft> {
        self.is_dirty().then(|| SavedDraft {
            config: self.config.clone(),
            selected: self.selected.clone(),
            baseline: self.baseline.clone(),
            renames: self.renames.0.clone(),
        })
    }

    pub fn config(&self) -> &FanctrlConfig {
        &self.config
    }

    pub fn selected(&self) -> &str {
        &self.selected
    }

    /// The selected strategy; `None` only if the service has no strategies.
    pub fn strategy(&self) -> Option<&Strategy> {
        self.config.strategies.get(&self.selected)
    }

    /// Whether there is anything to apply or revert.
    pub fn is_dirty(&self) -> bool {
        !same(&self.config, &self.baseline)
    }

    pub fn is_applying(&self) -> bool {
        self.applying.is_some()
    }

    /// Whether someone else changed the configuration since editing began.
    pub fn changed_outside(&self) -> bool {
        !same(&self.service, &self.baseline)
            && !self
                .applying
                .as_ref()
                .is_some_and(|(applying, _)| same(&self.service, applying))
    }

    /// Takes in the configuration reported by the service.
    pub fn sync(&mut self, reported: &FanctrlConfig) {
        if self.replaced.iter().any(|old| same(old, reported)) {
            return;
        }
        self.replaced.clear();
        if !same(&self.service, reported) {
            self.service = reported.clone();
        }
        let nothing_to_keep = !self.is_dirty() || same(&self.config, &self.service);
        if self.applying.is_none() && nothing_to_keep && self.changed_outside() {
            if self.is_dirty() {
                // The service runs the edits already: an apply from a window
                // that has closed since, or one whose reply was an error.
                self.applied.push(self.renames.clone());
            }
            self.revert();
        }
    }

    /// Drops the edits in favor of what the service runs.
    pub fn revert(&mut self) {
        self.baseline = self.service.clone();
        self.config = self.service.clone();
        self.renames = Renames::default();
        if !self.config.strategies.contains_key(&self.selected) {
            self.selected = initial_selection(&self.config);
        }
    }

    /// Marks the draft as being applied and returns the configuration to send.
    pub fn start_apply(&mut self) -> FanctrlConfig {
        self.applying = Some((self.config.clone(), self.renames.clone()));
        self.config.clone()
    }

    /// Records the outcome of an apply. Edits made in the meantime stay unsaved.
    pub fn finish_apply(&mut self, succeeded: bool) {
        let Some((applied, renames)) = self.applying.take().filter(|_| succeeded) else {
            return;
        };
        self.renames = self.renames.since(&renames);
        self.applied.push(renames);
        self.replaced
            .push(std::mem::replace(&mut self.baseline, applied.clone()));
        self.replaced
            .push(std::mem::replace(&mut self.service, applied));
        self.replaced.retain(|old| !same(old, &self.service));
    }

    /// Returns the new name of the strategy the service knew as `name`, if an
    /// apply has renamed it since the last call.
    pub fn take_applied_rename(&mut self, name: &str) -> Option<String> {
        let applied = std::mem::take(&mut self.applied);
        let renamed = applied.iter().fold(name.to_owned(), |name, renames| {
            renames.current(&name).to_owned()
        });
        (renamed != name).then_some(renamed)
    }

    /// What the draft calls the strategy the service knows as `name`.
    pub fn current_name<'a>(&'a self, name: &'a str) -> &'a str {
        self.renames.current(name)
    }

    /// What the service calls the selected strategy; `None` if it has yet to
    /// be applied.
    pub fn selected_in_service(&self) -> Option<&str> {
        self.renames
            .original(&self.selected)
            .filter(|name| self.baseline.strategies.contains_key(*name))
    }

    pub fn select(&mut self, name: &str) {
        if self.config.strategies.contains_key(name) {
            name.clone_into(&mut self.selected);
        }
    }

    pub fn set_curve(&mut self, curve: Vec<CurvePoint>) {
        self.edit_strategy(|strategy| strategy.speed_curve = curve);
    }

    pub fn set_update_frequency(&mut self, seconds: Option<u32>) {
        self.edit_strategy(|strategy| strategy.fan_speed_update_frequency = seconds);
    }

    pub fn set_moving_average(&mut self, seconds: Option<u32>) {
        self.edit_strategy(|strategy| strategy.moving_average_interval = seconds);
    }

    /// Adds and selects a strategy with a starter curve.
    pub fn add(&mut self) -> Result<(), String> {
        let name = edit::unique_name(&self.config, "new-strategy");
        self.config = edit::add_strategy(&self.config, &name)?;
        self.selected = name;
        Ok(())
    }

    /// Copies the selected strategy and selects the copy.
    pub fn duplicate(&mut self) -> Result<(), String> {
        let name = edit::unique_name(&self.config, &format!("{}-copy", self.selected));
        self.config = edit::duplicate_strategy(&self.config, &self.selected, &name)?;
        self.selected = name;
        Ok(())
    }

    /// Renames and selects a strategy.
    pub fn rename(&mut self, from: &str, to: &str) -> Result<(), String> {
        self.config = edit::rename_strategy(&self.config, from, to)?;
        self.renames.rename(from, to);
        to.clone_into(&mut self.selected);
        Ok(())
    }

    /// Deletes the selected strategy and selects the first one left. Refused
    /// for `charging`, the service's name of the charging strategy.
    pub fn delete(&mut self, charging: &str) -> Result<(), String> {
        if !charging.is_empty() && self.selected == self.current_name(charging) {
            return Err(format!(
                "Cannot delete '{}': it is the charging strategy",
                self.selected
            ));
        }
        self.config = edit::delete_strategy(&self.config, &self.selected)?;
        self.renames.delete(&self.selected);
        self.selected = first_strategy(&self.config);
        Ok(())
    }

    /// Makes the selected strategy the default.
    pub fn set_default(&mut self) -> Result<(), String> {
        self.config = edit::set_default_strategy(&self.config, &self.selected)?;
        Ok(())
    }

    /// Uses the selected strategy on battery.
    pub fn set_discharging(&mut self) -> Result<(), String> {
        self.config = edit::set_discharging_strategy(&self.config, &self.selected)?;
        Ok(())
    }

    pub fn clear_discharging(&mut self) -> Result<(), String> {
        self.config = edit::set_discharging_strategy(&self.config, "")?;
        Ok(())
    }

    /// Adds and selects an imported strategy, or replaces the whole
    /// configuration with an imported one.
    pub fn import(&mut self, payload: ImportPayload) {
        match payload {
            ImportPayload::Strategy { name, strategy } => {
                let imported = import_strategy(&self.config, &name, strategy);
                self.config = imported.config;
                self.selected = imported.name;
            }
            ImportPayload::Config(config) => {
                self.selected = initial_selection(&config);
                self.config = config;
                self.renames = Renames::default();
            }
        }
    }

    fn edit_strategy(&mut self, change: impl FnOnce(&mut Strategy)) {
        if let Some(mut strategy) = self.strategy().cloned() {
            change(&mut strategy);
            self.config = edit::update_strategy(&self.config, &self.selected, strategy);
        }
    }
}

/// Equality that also compares the order of the strategies, which is part of
/// the configuration but ignored by `==`.
fn same(a: &FanctrlConfig, b: &FanctrlConfig) -> bool {
    a == b && a.strategies.keys().eq(b.strategies.keys())
}

fn initial_selection(config: &FanctrlConfig) -> String {
    if config.strategies.contains_key(&config.default_strategy) {
        config.default_strategy.clone()
    } else {
        first_strategy(config)
    }
}

fn first_strategy(config: &FanctrlConfig) -> String {
    config.strategies.keys().next().cloned().unwrap_or_default()
}

#[cfg(test)]
mod tests;
