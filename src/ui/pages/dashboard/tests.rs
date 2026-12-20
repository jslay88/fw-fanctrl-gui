use std::rc::Rc;

use gpui_kit::base::test_support::ElementSnapshot;
use gpui_kit::base::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{px, size, Entity, TestAppContext, WindowHandle};

use super::{power_label, DashboardPage};
use crate::ipc::Request;
use crate::models::{fixtures, TelemetrySnapshot};
use crate::power::PowerState;
use crate::ui::model::AppModel;
use crate::ui::testing::{self, act, FakeBackend};

const METRICS: [&str; 4] = ["Temperature", "Effective temp", "Fan speed", "Fan RPM"];

struct Page {
    window: WindowHandle<Root>,
    model: Entity<AppModel>,
    backend: Rc<FakeBackend>,
}

fn open(snapshot: Option<TelemetrySnapshot>, cx: &mut TestAppContext) -> Page {
    let (backend, model) = testing::model_with(snapshot, cx);
    let shown = model.clone();
    let (window, _) = testing::open(cx, |window, cx| {
        gpui_kit::AppContext::new(cx, |cx| DashboardPage::new(shown, window, cx))
    });
    Page {
        window,
        model,
        backend,
    }
}

/// The healthy snapshot with the given strategy active.
fn running(strategy: &str) -> TelemetrySnapshot {
    let mut snapshot = fixtures::snapshot();
    let state = snapshot.state.as_mut().unwrap();
    strategy.clone_into(&mut state.strategy);
    state.is_default = strategy == state.configuration.data.default_strategy;
    snapshot
}

fn paused() -> TelemetrySnapshot {
    let mut snapshot = fixtures::snapshot();
    snapshot.state.as_mut().unwrap().active = false;
    snapshot
}

impl Page {
    fn find(&self, id: &'static str, cx: &mut TestAppContext) -> Option<ElementSnapshot> {
        act(self.window, cx, |window, _| window.try_find(id))
    }

    fn label(&self, id: &'static str, cx: &mut TestAppContext) -> Option<String> {
        self.find(id, cx)?.label().map(str::to_owned)
    }

    fn strategy(&self, cx: &mut TestAppContext) -> String {
        let picker = self.find("strategy", cx).unwrap();
        picker.value().unwrap().to_owned()
    }

    fn click(&self, id: &'static str, cx: &mut TestAppContext) {
        act(self.window, cx, |window, cx| window.click(id, cx));
    }

    fn pick(&self, option: &'static str, cx: &mut TestAppContext) {
        self.click("strategy", cx);
        self.click(option, cx);
    }

    fn record(&self, snapshot: TelemetrySnapshot, cx: &mut TestAppContext) {
        self.model
            .update(cx, |model, cx| model.record(snapshot, cx));
        cx.run_until_parked();
    }

    fn requests(&self) -> Vec<Request> {
        self.backend.requests.borrow().clone()
    }
}

#[gpui_kit::test]
fn waits_for_telemetry(cx: &mut TestAppContext) {
    let page = open(None, cx);
    assert_eq!(
        page.label("waiting", cx).as_deref(),
        Some("Waiting for the fw-fanctrl service...")
    );

    page.record(fixtures::unavailable_snapshot(), cx);
    assert_eq!(
        page.label("waiting", cx),
        fixtures::unavailable_snapshot().error
    );
    assert!(page.find("strategy", cx).is_none());

    page.record(running("agile"), cx);
    assert!(page.find("waiting", cx).is_none());
    assert_eq!(page.strategy(cx), "agile");
}

#[gpui_kit::test]
fn shows_the_readings(cx: &mut TestAppContext) {
    let page = open(Some(fixtures::snapshot()), cx);
    let expected = [
        ("55.0°C", "avg 54.5°C"),
        ("54.0°C", "used for the curve"),
        ("20%", "target"),
        ("2000 / 2200", "2 fans"),
    ];
    for (id, (value, detail)) in METRICS.into_iter().zip(expected) {
        let metric = page.find(id, cx).unwrap();
        assert_eq!(metric.value(), Some(value));
        assert_eq!(metric.description(), Some(detail));
    }

    for (rpms, value, detail) in [(vec![], "n/a", "measured"), (vec![900], "900", "measured")] {
        let snapshot = TelemetrySnapshot {
            fan_rpms: rpms,
            ..fixtures::snapshot()
        };
        page.record(snapshot, cx);
        let metric = page.find("Fan RPM", cx).unwrap();
        assert_eq!(metric.value(), Some(value));
        assert_eq!(metric.description(), Some(detail));
    }
}

#[gpui_kit::test]
fn draws_sparklines_once_history_accumulates(cx: &mut TestAppContext) {
    let page = open(Some(fixtures::snapshot()), cx);
    assert!(page.find("sparkline-Temperature", cx).is_none());

    page.record(fixtures::snapshot(), cx);
    for id in [
        "sparkline-Temperature",
        "sparkline-Effective temp",
        "sparkline-Fan speed",
        "sparkline-Fan RPM",
    ] {
        assert!(page.find(id, cx).is_some(), "{id}");
    }
}

#[gpui_kit::test]
fn the_metrics_wrap_in_narrow_windows(cx: &mut TestAppContext) {
    let page = open(Some(fixtures::snapshot()), cx);
    for (width, rows) in [(1024., 1), (1023., 2)] {
        cx.simulate_window_resize(page.window.into(), size(px(width), px(800.)));
        let mut tops = METRICS.map(|id| page.find(id, cx).unwrap().bounds().top());
        tops.sort();
        let distinct = tops.chunk_by(|a, b| a == b).count();
        assert_eq!(distinct, rows, "at {width}px");
    }
}

#[gpui_kit::test]
fn switches_strategy(cx: &mut TestAppContext) {
    let page = open(Some(fixtures::snapshot()), cx);
    assert_eq!(page.strategy(cx), "quiet");

    page.pick("strategy-1", cx);
    assert_eq!(page.requests(), [Request::SetStrategy("balanced".into())]);
    assert_eq!(page.strategy(cx), "balanced", "shown before telemetry");

    page.record(running("agile"), cx);
    assert_eq!(page.strategy(cx), "agile", "the service has the last word");
}

#[gpui_kit::test]
fn a_failed_switch_is_reported_and_reverted(cx: &mut TestAppContext) {
    let page = open(Some(fixtures::snapshot()), cx);
    page.backend
        .replies
        .borrow_mut()
        .push_back(Err("nope".to_owned()));
    page.pick("strategy-1", cx);
    assert_eq!(page.label("dashboard-error", cx).as_deref(), Some("nope"));
    assert_eq!(page.strategy(cx), "quiet");

    page.click("toggle-control", cx);
    assert!(page.find("dashboard-error", cx).is_none());
}

#[gpui_kit::test]
fn pauses_and_resumes(cx: &mut TestAppContext) {
    let page = open(Some(fixtures::snapshot()), cx);
    assert!(page.find("paused", cx).is_none());
    page.click("toggle-control", cx);

    page.record(paused(), cx);
    assert!(page
        .label("paused", cx)
        .unwrap()
        .starts_with("Fan control is paused"));
    page.click("toggle-control", cx);
    assert_eq!(page.requests(), [Request::Pause, Request::Resume]);
}

#[gpui_kit::test]
fn offers_reset_unless_the_default_is_active(cx: &mut TestAppContext) {
    let page = open(Some(fixtures::snapshot()), cx);
    assert!(page.find("default-strategy", cx).is_some());
    assert!(page.find("reset-strategy", cx).is_none());

    page.record(running("agile"), cx);
    assert!(page.find("default-strategy", cx).is_none());
    page.click("reset-strategy", cx);
    assert_eq!(page.requests(), [Request::ResetStrategy]);
}

#[gpui_kit::test]
fn controls_are_disabled_while_a_request_runs(cx: &mut TestAppContext) {
    let page = open(Some(running("agile")), cx);
    let controls = ["strategy", "reset-strategy", "toggle-control"];
    let disabled = |page: &Page, cx: &mut TestAppContext| {
        controls.map(|id| page.find(id, cx).unwrap().disabled() == Some(true))
    };
    assert_eq!(disabled(&page, cx), [false; 3]);

    // The reply is only delivered once `act` lets the window settle.
    act(page.window, cx, |window, cx| {
        window.click("toggle-control", cx);
        for id in controls {
            assert_eq!(window.find(id).disabled(), Some(true), "{id}");
        }
        window.click("reset-strategy", cx);
    });
    assert_eq!(page.requests(), [Request::Pause]);
    assert_eq!(disabled(&page, cx), [false; 3]);
}

#[gpui_kit::test]
fn shows_the_power_state_when_known(cx: &mut TestAppContext) {
    let page = open(Some(fixtures::snapshot()), cx);
    assert_eq!(page.label("power", cx).as_deref(), Some("On AC"));
    page.record(
        TelemetrySnapshot {
            power: PowerState::Unknown,
            ..fixtures::snapshot()
        },
        cx,
    );
    assert!(page.find("power", cx).is_none());

    assert_eq!(power_label(PowerState::Charging), Some("Charging"));
    assert_eq!(power_label(PowerState::Discharging), Some("On battery"));
}
