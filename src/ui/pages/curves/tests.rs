use std::fs;
use std::rc::Rc;

use futures::channel::oneshot;
use futures::future::BoxFuture;
use futures::FutureExt;
use gpui_kit::base::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, Entity, TestAppContext, WindowHandle};

use super::CurvesPage;
use crate::ipc::{Backend, Reply, Request, RequestResult, SavedDraft, Welcome};
use crate::models::{fixtures, CurvePoint, FanctrlConfig};
use crate::ui::curve_chart::CurveEdited;
use crate::ui::model::AppModel;
use crate::ui::testing::{self, act, FakeBackend};

struct Fixture {
    window: WindowHandle<Root>,
    page: Entity<CurvesPage>,
    model: Entity<AppModel>,
    backend: Rc<FakeBackend>,
}

fn open((backend, model): (Rc<FakeBackend>, Entity<AppModel>), cx: &mut TestAppContext) -> Fixture {
    let shown = model.clone();
    let (window, page) = testing::open(cx, |window, cx| {
        cx.new(|cx| CurvesPage::new(shown, window, cx))
    });
    Fixture {
        window,
        page,
        model,
        backend,
    }
}

fn open_healthy(cx: &mut TestAppContext) -> Fixture {
    open(testing::model(cx), cx)
}

fn with_frequency(seconds: u32) -> FanctrlConfig {
    let mut config = fixtures::config();
    config.strategies["quiet"].fan_speed_update_frequency = Some(seconds);
    config
}

impl Fixture {
    fn click(&self, id: &'static str, cx: &mut TestAppContext) {
        act(self.window, cx, |window, cx| window.click(id, cx));
    }

    fn shows(&self, id: &'static str, cx: &mut TestAppContext) -> bool {
        act(self.window, cx, |window, _| window.try_find(id).is_some())
    }

    fn enabled(&self, id: &'static str, cx: &mut TestAppContext) -> bool {
        act(self.window, cx, |window, _| {
            window.find(id).disabled() != Some(true)
        })
    }

    fn type_frequency(&self, text: &str, cx: &mut TestAppContext) {
        act(self.window, cx, |window, cx| {
            window.click("update-frequency", cx);
            window.press("secondary-a", cx);
            window.press("backspace", cx);
        });
        act(self.window, cx, |window, cx| window.input(text, cx));
    }

    fn frequency(&self, cx: &mut TestAppContext) -> String {
        act(self.window, cx, |window, _| {
            let field = window.find("update-frequency");
            field.value().unwrap_or_default().to_owned()
        })
    }

    fn report(&self, config: FanctrlConfig, cx: &mut TestAppContext) {
        let mut snapshot = fixtures::snapshot();
        snapshot.state.as_mut().unwrap().configuration.data = config;
        self.model
            .update(cx, |model, cx| model.record(snapshot, cx));
        cx.run_until_parked();
    }

    fn error(&self, cx: &mut TestAppContext) -> Option<String> {
        self.page
            .read_with(cx, |page, _| page.error.as_ref().map(ToString::to_string))
    }

    fn selected(&self, cx: &mut TestAppContext) -> String {
        self.page.read_with(cx, |page, _| {
            page.draft.as_ref().unwrap().selected().to_owned()
        })
    }

    /// The configurations sent to the service.
    fn applied(&self) -> Vec<FanctrlConfig> {
        let requests = self.backend.requests.borrow();
        let configs = requests.iter().filter_map(|request| match request {
            Request::ApplyConfig(config) => Some(config.clone()),
            _ => None,
        });
        configs.collect()
    }
}

#[gpui_kit::test]
fn waits_for_the_first_configuration(cx: &mut TestAppContext) {
    let page = open(testing::model_with(None, cx), cx);
    assert!(page.shows("waiting", cx));
    page.report(fixtures::config(), cx);
    assert!(!page.shows("waiting", cx));
    assert_eq!(page.selected(cx), "quiet");
    assert_eq!(page.frequency(cx), "5");
    assert!(!page.enabled("apply", cx));
    assert!(!page.enabled("revert", cx));
}

#[gpui_kit::test]
fn keeps_the_editor_while_the_service_is_down(cx: &mut TestAppContext) {
    let page = open_healthy(cx);
    page.type_frequency("7", cx);
    page.model.update(cx, |model, cx| {
        model.record(fixtures::unavailable_snapshot(), cx);
    });
    cx.run_until_parked();
    assert!(page.shows("unsaved", cx));
    assert_eq!(page.frequency(cx), "7");
}

#[gpui_kit::test]
fn applies_an_edit(cx: &mut TestAppContext) {
    let page = open_healthy(cx);
    page.type_frequency("7", cx);
    assert!(page.shows("unsaved", cx));
    page.click("apply", cx);
    assert_eq!(page.applied(), [with_frequency(7)]);
    assert!(!page.shows("unsaved", cx));
    assert!(!page.enabled("apply", cx));

    // Telemetry still reporting the old configuration changes nothing.
    page.report(fixtures::config(), cx);
    assert_eq!(page.frequency(cx), "7");
    assert!(!page.shows("changed-outside", cx));
}

#[gpui_kit::test]
fn applies_a_curve_drawn_in_the_chart(cx: &mut TestAppContext) {
    let page = open_healthy(cx);
    let curve = vec![CurvePoint { temp: 0, speed: 9 }];
    let chart = page.page.read_with(cx, |page, _| page.chart.clone());
    act(page.window, cx, |_, cx| {
        chart.update(cx, |_, cx| cx.emit(CurveEdited(curve.clone())));
    });
    page.click("apply", cx);
    assert_eq!(page.applied()[0].strategies["quiet"].speed_curve, curve);
}

#[gpui_kit::test]
fn a_cleared_setting_is_left_out(cx: &mut TestAppContext) {
    let page = open_healthy(cx);
    page.type_frequency("", cx);
    page.click("apply", cx);
    let quiet = &page.applied()[0].strategies["quiet"];
    assert_eq!(quiet.fan_speed_update_frequency, None);
}

#[gpui_kit::test]
fn a_failed_apply_shows_why_and_keeps_the_edits(cx: &mut TestAppContext) {
    let page = open_healthy(cx);
    page.type_frequency("9", cx);
    let failure = Err("invalid configuration: boom".to_owned());
    page.backend.replies.borrow_mut().push_back(failure);
    page.click("apply", cx);
    act(page.window, cx, |window, _| {
        let banner = window.find("curves-error");
        assert_eq!(banner.label(), Some("invalid configuration: boom"));
    });
    assert!(page.enabled("apply", cx));

    page.click("apply", cx);
    assert_eq!(page.error(cx), None);
    assert!(!page.shows("unsaved", cx));
}

/// Answers requests only when told to.
struct SlowBackend(std::cell::RefCell<Vec<oneshot::Sender<RequestResult>>>);

impl Backend for SlowBackend {
    fn request(&self, _: Request) -> BoxFuture<'static, RequestResult> {
        let (sender, receiver) = oneshot::channel();
        self.0.borrow_mut().push(sender);
        receiver.map(|reply| reply.unwrap()).boxed()
    }

    fn keep_draft(&self, _: Option<SavedDraft>) {}
}

#[gpui_kit::test]
fn edits_during_an_apply_are_kept(cx: &mut TestAppContext) {
    let backend = Rc::new(SlowBackend(std::cell::RefCell::default()));
    let welcome = Welcome {
        snapshot: Some(fixtures::snapshot()),
        ..Welcome::default()
    };
    let model = cx.update(|cx| {
        gpui_kit::init(cx);
        AppModel::new(Rc::clone(&backend) as Rc<dyn Backend>, welcome, cx)
    });
    let page = open((Rc::default(), model), cx);

    page.type_frequency("7", cx);
    page.click("apply", cx);
    assert!(!page.enabled("apply", cx));
    assert!(!page.enabled("revert", cx));
    page.type_frequency("9", cx);

    let reply = backend.0.borrow_mut().pop().unwrap();
    reply.send(Ok(Reply::Done)).unwrap();
    cx.run_until_parked();
    page.report(with_frequency(7), cx);
    assert_eq!(page.frequency(cx), "9");
    assert!(page.enabled("apply", cx));
    assert!(!page.shows("changed-outside", cx));
}

/// Opens the page as a new window would after the one of `page` closed.
fn reopen(page: &Fixture, service: FanctrlConfig, cx: &mut TestAppContext) -> Fixture {
    let mut snapshot = fixtures::snapshot();
    snapshot.state.as_mut().unwrap().configuration.data = service;
    let welcome = Welcome {
        snapshot: Some(snapshot),
        draft: page.backend.draft.borrow().clone().map(Box::new),
        ..Welcome::default()
    };
    let backend = Rc::new(FakeBackend::default());
    let model = cx.update(|cx| AppModel::new(Rc::clone(&backend) as _, welcome, cx));
    open((backend, model), cx)
}

#[gpui_kit::test]
fn unsaved_edits_survive_closing_the_window(cx: &mut TestAppContext) {
    let page = open_healthy(cx);
    assert_eq!(*page.backend.draft.borrow(), None);
    page.type_frequency("9", cx);

    let same = reopen(&page, fixtures::config(), cx);
    assert_eq!(same.frequency(cx), "9");
    assert!(same.shows("unsaved", cx));
    assert!(!same.shows("changed-outside", cx));

    let changed = reopen(&page, with_frequency(7), cx);
    assert_eq!(changed.frequency(cx), "9");
    assert!(changed.shows("changed-outside", cx));

    let applied = reopen(&page, with_frequency(9), cx);
    assert!(!applied.shows("unsaved", cx), "an apply finished meanwhile");

    page.click("revert", cx);
    assert_eq!(*page.backend.draft.borrow(), None);
}

#[gpui_kit::test]
fn revert_restores_the_service_configuration(cx: &mut TestAppContext) {
    let page = open_healthy(cx);
    page.type_frequency("9", cx);
    page.click("revert", cx);
    assert!(!page.shows("unsaved", cx));
    assert_eq!(page.frequency(cx), "5");
}

#[gpui_kit::test]
fn outside_changes_are_followed_or_announced(cx: &mut TestAppContext) {
    let page = open_healthy(cx);
    page.report(with_frequency(8), cx);
    assert_eq!(page.frequency(cx), "8");
    assert!(!page.shows("changed-outside", cx));

    page.type_frequency("9", cx);
    page.report(with_frequency(6), cx);
    assert_eq!(page.frequency(cx), "9");
    assert!(page.shows("changed-outside", cx));

    page.click("reload", cx);
    assert!(!page.shows("changed-outside", cx));
    assert_eq!(page.frequency(cx), "6");
}

#[gpui_kit::test]
fn warns_about_risky_curves(cx: &mut TestAppContext) {
    let page = open_healthy(cx);
    assert!(!act(page.window, cx, |window, _| {
        window.try_find(("curve-warning", 0_usize)).is_some()
    }));
    let mut risky = fixtures::config();
    risky.strategies["quiet"] = fixtures::strategy(&[(0, 0), (100, 20)]);
    page.report(risky, cx);
    act(page.window, cx, |window, _| {
        let warning = window.find(("curve-warning", 0_usize));
        assert!(warning.label().unwrap().contains("may overheat"));
    });
}

#[gpui_kit::test]
fn a_refused_edit_is_explained_until_the_next_one(cx: &mut TestAppContext) {
    let page = open_healthy(cx);
    page.click("delete-strategy", cx);
    assert!(page.error(cx).unwrap().contains("default strategy"));
    assert!(!page.shows("unsaved", cx));
    page.click("duplicate-strategy", cx);
    assert_eq!(page.error(cx), None);
    assert!(page.shows("strategy-quiet-copy", cx));
}

#[gpui_kit::test]
fn renaming_edits_the_draft(cx: &mut TestAppContext) {
    let page = open_healthy(cx);
    page.click("rename-strategy", cx);
    act(page.window, cx, |window, cx| {
        window.input("silent", cx);
        window.press("enter", cx);
    });
    assert_eq!(page.selected(cx), "silent");
    page.click("apply", cx);
    assert_eq!(page.applied()[0].default_strategy, "silent");
}

#[gpui_kit::test]
fn charging_applies_without_touching_the_draft(cx: &mut TestAppContext) {
    let page = open_healthy(cx);
    page.click("strategy-agile", cx);
    page.click("set-charging", cx);
    assert!(!page.shows("unsaved", cx));
    act(page.window, cx, |window, _| {
        let row = window.find("strategy-agile");
        assert_eq!(row.label(), Some("agile, Charging strategy"));
    });
    page.click("clear-charging", cx);

    let sent = page.backend.requests.borrow().clone();
    let charging = sent.iter().map(|request| match request {
        Request::UpdateSettings(settings) => settings.charging_strategy.as_str(),
        _ => panic!("unexpected request {request:?}"),
    });
    assert_eq!(charging.collect::<Vec<_>>(), ["agile", ""]);
}

#[gpui_kit::test]
fn a_rejected_charging_strategy_is_reported(cx: &mut TestAppContext) {
    let page = open_healthy(cx);
    let failure = Err("disk full".to_owned());
    page.backend.replies.borrow_mut().push_back(failure);
    page.click("set-charging", cx);
    assert_eq!(page.error(cx).as_deref(), Some("disk full"));
}

#[gpui_kit::test]
fn imports_files_into_the_draft(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("strategy.json");
    fs::write(
        &path,
        r#"{"format":"fw-fanctrl-gui/strategy","name":"imported",
            "strategy":{"speedCurve":[{"temp":0,"speed":10}]}}"#,
    )
    .unwrap();
    let page = open_healthy(cx);

    page.click("import", cx);
    cx.simulate_path_prompt_response(|_| Some(vec![path.clone()]));
    cx.run_until_parked();
    assert_eq!(page.selected(cx), "imported");
    assert!(page.shows("unsaved", cx));

    fs::write(&path, "not json").unwrap();
    page.click("import", cx);
    cx.simulate_path_prompt_response(|_| Some(vec![path.clone()]));
    cx.run_until_parked();
    assert!(page.error(cx).unwrap().contains("not valid JSON"));

    page.click("import", cx);
    cx.simulate_path_prompt_response(|_| Some(vec![dir.path().join("gone.json")]));
    cx.run_until_parked();
    assert!(page.error(cx).unwrap().starts_with("Could not read"));
    assert_eq!(page.selected(cx), "imported");
}

#[gpui_kit::test]
fn exports_the_draft(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let page = open_healthy(cx);
    for (button, name) in [("export-selected", "one"), ("export-all", "all")] {
        page.click(button, cx);
        cx.simulate_new_path_selection(|_| Some(dir.path().join(name)));
        cx.run_until_parked();
    }
    assert_eq!(page.error(cx), None);
    let read = |name| -> serde_json::Value {
        serde_json::from_slice(&fs::read(dir.path().join(name)).unwrap()).unwrap()
    };
    assert_eq!(read("one.json")["name"], "quiet");
    assert_eq!(read("all.json")["defaultStrategy"], "quiet");

    page.click("export-all", cx);
    cx.simulate_new_path_selection(|_| Some(dir.path().join("missing/all.json")));
    cx.run_until_parked();
    assert!(page.error(cx).unwrap().starts_with("Could not save"));
}

#[gpui_kit::test]
fn cancelling_a_dialog_changes_nothing(cx: &mut TestAppContext) {
    let page = open_healthy(cx);
    page.click("import", cx);
    cx.simulate_path_prompt_response(|_| None);
    page.click("export-all", cx);
    cx.simulate_new_path_selection(|_| None);
    cx.run_until_parked();
    assert_eq!(page.error(cx), None);
    assert!(!page.shows("unsaved", cx));
}

#[gpui_kit::test]
fn the_charging_strategy_follows_a_rename_once_applied(cx: &mut TestAppContext) {
    let page = open_healthy(cx);
    page.click("strategy-agile", cx);
    page.click("set-charging", cx);
    page.click("rename-strategy", cx);
    act(page.window, cx, |window, cx| {
        window.input("fast", cx);
        window.press("enter", cx);
    });
    let charging = |cx: &mut TestAppContext| {
        page.model
            .read_with(cx, |model, _| model.settings().charging_strategy.clone())
    };
    let label = |cx: &mut TestAppContext| {
        act(page.window, cx, |window, _| {
            window.find("strategy-fast").label().map(str::to_owned)
        })
    };
    assert_eq!(charging(cx), "agile", "the service has the old name");
    assert_eq!(label(cx).as_deref(), Some("fast, Charging strategy"));
    page.click("delete-strategy", cx);
    assert!(page.error(cx).unwrap().contains("charging strategy"));

    page.click("apply", cx);
    assert_eq!(charging(cx), "fast");
    assert_eq!(label(cx).as_deref(), Some("fast, Charging strategy"));
    let requests = page.backend.requests.borrow();
    assert!(matches!(requests.last(), Some(Request::UpdateSettings(_))));
}

#[gpui_kit::test]
fn a_strategy_the_service_does_not_have_cannot_be_used_for_charging(cx: &mut TestAppContext) {
    let page = open_healthy(cx);
    page.click("new-strategy", cx);
    page.click("set-charging", cx);
    assert!(page
        .error(cx)
        .unwrap()
        .starts_with("Apply the configuration"));
    assert!(page.backend.requests.borrow().is_empty());
}
