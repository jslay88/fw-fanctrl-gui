use super::Draft;
use crate::models::fixtures::{config, strategy};
use crate::models::FanctrlConfig;
use crate::porting::ImportPayload;

fn with_frequency(seconds: u32) -> FanctrlConfig {
    let mut config = config();
    config.strategies["quiet"].fan_speed_update_frequency = Some(seconds);
    config
}

/// A draft whose update frequency was edited to 7 seconds.
fn edited() -> Draft {
    let mut draft = Draft::new(config());
    draft.set_update_frequency(Some(7));
    draft
}

fn names(draft: &Draft) -> Vec<&str> {
    draft
        .config()
        .strategies
        .keys()
        .map(String::as_str)
        .collect()
}

#[test]
fn starts_clean_on_the_default_strategy() {
    let draft = Draft::new(config());
    assert_eq!(draft.selected(), "quiet");
    assert!(!draft.is_dirty());
    assert!(!draft.changed_outside());
}

#[test]
fn falls_back_to_the_first_strategy_without_a_valid_default() {
    let mut broken = config();
    broken.default_strategy = "gone".to_owned();
    assert_eq!(Draft::new(broken.clone()).selected(), "quiet");
    broken.strategies.clear();
    assert!(Draft::new(broken).strategy().is_none());
}

#[test]
fn follows_the_service_while_clean() {
    let mut draft = Draft::new(config());
    draft.select("agile");
    draft.sync(&with_frequency(8));
    assert_eq!(*draft.config(), with_frequency(8));
    assert_eq!(draft.selected(), "agile");
    assert!(!draft.is_dirty());

    let mut without_agile = config();
    without_agile.strategies.shift_remove("agile");
    draft.sync(&without_agile);
    assert_eq!(draft.selected(), "quiet");
}

#[test]
fn keeps_edits_when_the_service_changes() {
    let mut draft = edited();
    draft.sync(&with_frequency(8));
    assert_eq!(*draft.config(), with_frequency(7));
    assert!(draft.is_dirty());
    assert!(draft.changed_outside());

    draft.revert();
    assert_eq!(*draft.config(), with_frequency(8));
    assert!(!draft.is_dirty());
    assert!(!draft.changed_outside());
}

#[test]
fn undoing_every_edit_is_clean_again() {
    let mut draft = edited();
    draft.set_update_frequency(Some(5));
    assert!(!draft.is_dirty());
}

#[test]
fn an_outside_change_matching_the_edits_is_not_a_conflict() {
    let mut draft = edited();
    draft.sync(&with_frequency(7));
    assert!(!draft.is_dirty());
    assert!(!draft.changed_outside());
}

#[test]
fn reordered_strategies_count_as_a_change() {
    let mut reordered = config();
    reordered.strategies.reverse();
    let mut draft = Draft::new(config());
    draft.import(ImportPayload::Config(reordered.clone()));
    assert!(draft.is_dirty());

    draft.revert();
    draft.sync(&reordered);
    assert_eq!(names(&draft), ["agile", "balanced", "quiet"]);
}

#[test]
fn outdated_telemetry_does_not_undo_an_apply() {
    let mut draft = edited();
    assert_eq!(draft.start_apply(), with_frequency(7));
    draft.finish_apply(true);
    assert!(!draft.is_dirty());

    draft.sync(&config());
    assert_eq!(*draft.config(), with_frequency(7));

    draft.set_update_frequency(Some(9));
    draft.sync(&config());
    assert!(!draft.changed_outside());

    // Once the service confirms the apply, the old one is a change again.
    draft.sync(&with_frequency(7));
    draft.sync(&config());
    assert!(draft.changed_outside());
}

#[test]
fn applying_over_an_outside_change_replaces_it() {
    let mut draft = edited();
    draft.sync(&with_frequency(8));
    draft.start_apply();
    draft.finish_apply(true);
    draft.sync(&with_frequency(8));
    assert_eq!(*draft.config(), with_frequency(7));
    assert!(!draft.changed_outside());
}

#[test]
fn outdated_telemetry_is_ignored_across_back_to_back_applies() {
    let mut draft = edited();
    draft.start_apply();
    draft.finish_apply(true);
    draft.set_update_frequency(Some(9));
    draft.start_apply();
    draft.finish_apply(true);
    for outdated in [config(), with_frequency(7)] {
        draft.sync(&outdated);
        assert_eq!(*draft.config(), with_frequency(9));
    }
}

#[test]
fn telemetry_may_report_the_new_configuration_before_the_reply() {
    let mut draft = edited();
    draft.start_apply();
    draft.sync(&with_frequency(7));
    assert!(draft.is_applying());
    assert!(!draft.changed_outside());

    draft.finish_apply(true);
    assert!(!draft.is_dirty());
    assert!(!draft.changed_outside());
}

#[test]
fn edits_made_while_applying_stay_unsaved() {
    let mut draft = edited();
    draft.start_apply();
    draft.set_update_frequency(Some(9));
    draft.sync(&with_frequency(7));
    draft.finish_apply(true);
    draft.sync(&with_frequency(7));
    assert_eq!(*draft.config(), with_frequency(9));
    assert!(draft.is_dirty());
    assert!(!draft.changed_outside());

    // Editing back to the old configuration differs from the applied one.
    let mut draft = edited();
    draft.start_apply();
    draft.set_update_frequency(Some(5));
    draft.sync(&with_frequency(7));
    draft.finish_apply(true);
    assert_eq!(*draft.config(), config());
    assert!(draft.is_dirty());
}

#[test]
fn a_failed_apply_keeps_the_edits() {
    let mut draft = edited();
    draft.start_apply();
    draft.finish_apply(false);
    draft.sync(&config());
    assert!(!draft.is_applying());
    assert!(draft.is_dirty());
    assert!(!draft.changed_outside());
}

#[test]
fn list_edits_choose_the_next_selection() {
    let mut draft = Draft::new(config());
    draft.add().unwrap();
    assert_eq!(draft.selected(), "new-strategy");
    draft.add().unwrap();
    assert_eq!(draft.selected(), "new-strategy-2");
    draft.select("agile");
    draft.duplicate().unwrap();
    assert_eq!(draft.selected(), "agile-copy");
    draft.rename("balanced", "even").unwrap();
    assert_eq!(draft.selected(), "even");
    draft.delete("").unwrap();
    assert_eq!(draft.selected(), "quiet");
    assert_eq!(
        names(&draft),
        [
            "quiet",
            "agile",
            "new-strategy",
            "new-strategy-2",
            "agile-copy"
        ]
    );

    draft.select("gone");
    assert_eq!(draft.selected(), "quiet");
}

#[test]
fn a_refused_edit_changes_nothing() {
    let mut draft = Draft::new(config());
    assert!(draft.delete("").unwrap_err().contains("default strategy"));
    assert!(draft.rename("agile", "balanced").is_err());
    assert_eq!(draft.selected(), "quiet");
    assert!(!draft.is_dirty());
}

#[test]
fn roles_follow_the_selection() {
    let mut draft = Draft::new(config());
    draft.select("agile");
    draft.set_default().unwrap();
    draft.set_discharging().unwrap();
    assert_eq!(draft.config().default_strategy, "agile");
    assert_eq!(draft.config().strategy_on_discharging, "agile");
    draft.clear_discharging().unwrap();
    assert_eq!(draft.config().strategy_on_discharging, "");
}

#[test]
fn imports_join_or_replace_the_draft() {
    let mut draft = Draft::new(config());
    draft.import(ImportPayload::Strategy {
        name: "quiet".to_owned(),
        strategy: strategy(&[(0, 10)]),
    });
    assert_eq!(draft.selected(), "quiet-2");
    assert_eq!(draft.strategy(), Some(&strategy(&[(0, 10)])));

    let mut other = config();
    other.default_strategy = "agile".to_owned();
    draft.import(ImportPayload::Config(other.clone()));
    assert_eq!(draft.selected(), "agile");
    assert_eq!(*draft.config(), other);
}

#[test]
fn renames_are_reported_once_applied() {
    let mut draft = Draft::new(config());
    draft.rename("agile", "fast").unwrap();
    draft.rename("fast", "brisk").unwrap();
    assert_eq!(draft.current_name("agile"), "brisk");
    assert_eq!(draft.selected_in_service(), Some("agile"));
    assert_eq!(draft.take_applied_rename("agile"), None);

    draft.start_apply();
    draft.rename("brisk", "rapid").unwrap();
    draft.finish_apply(true);
    assert_eq!(draft.take_applied_rename("agile").as_deref(), Some("brisk"));
    assert_eq!(draft.take_applied_rename("agile"), None);
    assert_eq!(draft.current_name("brisk"), "rapid");

    draft.start_apply();
    draft.finish_apply(false);
    assert_eq!(draft.take_applied_rename("brisk"), None);
    assert_eq!(draft.current_name("brisk"), "rapid");
}

#[test]
fn renames_tell_swapped_and_new_strategies_apart() {
    let mut draft = Draft::new(config());
    draft.rename("agile", "spare").unwrap();
    draft.rename("balanced", "agile").unwrap();
    draft.rename("spare", "balanced").unwrap();
    assert_eq!(draft.current_name("agile"), "balanced");
    assert_eq!(draft.current_name("balanced"), "agile");

    let mut draft = Draft::new(config());
    draft.rename("agile", "fast").unwrap();
    draft.add().unwrap();
    assert_eq!(draft.selected_in_service(), None);
    draft.rename("new-strategy", "agile").unwrap();
    draft.rename("agile", "other").unwrap();
    assert_eq!(draft.selected_in_service(), None);
    assert_eq!(draft.current_name("agile"), "fast");

    draft.rename("fast", "agile").unwrap();
    draft.revert();
    assert_eq!(draft.current_name("agile"), "agile");
}

#[test]
fn renames_count_as_applied_when_the_service_turns_out_to_run_them() {
    let mut closed = Draft::new(config());
    closed.rename("agile", "fast").unwrap();
    let saved = closed.unsaved().unwrap();

    let mut waiting = Draft::resume(saved.clone(), &config());
    assert_eq!(waiting.take_applied_rename("agile"), None);
    assert_eq!(waiting.current_name("agile"), "fast");

    let mut applied = Draft::resume(saved, closed.config());
    assert!(!applied.is_dirty());
    assert_eq!(
        applied.take_applied_rename("agile").as_deref(),
        Some("fast")
    );
}

#[test]
fn the_charging_strategy_cannot_be_deleted() {
    let mut draft = Draft::new(config());
    draft.rename("agile", "fast").unwrap();
    let refused = draft.delete("agile").unwrap_err();
    assert_eq!(refused, "Cannot delete 'fast': it is the charging strategy");
    draft.delete("balanced").unwrap();
}
