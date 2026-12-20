use std::io;
use std::rc::Rc;

use gpui_kit::base::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{point, px, AppContext, Entity, TestAppContext, WindowHandle};

use super::{MockAutostart, SettingsPage};
use crate::core::Role;
use crate::ipc::Request;
use crate::models::{fixtures, TelemetrySnapshot};
use crate::settings::{AppSettings, ThemePreference};
use crate::ui::model::AppModel;
use crate::ui::testing::{self, act, FakeBackend};

struct Page {
    backend: Rc<FakeBackend>,
    model: Entity<AppModel>,
    window: WindowHandle<Root>,
    view: Entity<SettingsPage>,
}

fn disabled_autostart() -> MockAutostart {
    let mut autostart = MockAutostart::new();
    autostart.expect_is_enabled().return_const(false);
    autostart
}

fn open(cx: &mut TestAppContext) -> Page {
    open_with(Some(fixtures::snapshot()), disabled_autostart(), cx)
}

fn open_with(
    snapshot: Option<TelemetrySnapshot>,
    autostart: MockAutostart,
    cx: &mut TestAppContext,
) -> Page {
    let (backend, model) = testing::model_with(snapshot, cx);
    let shown = model.clone();
    let (window, view) = testing::open(cx, |window, cx| {
        cx.new(|cx| SettingsPage::with_autostart(shown, Box::new(autostart), window, cx))
    });
    Page {
        backend,
        model,
        window,
        view,
    }
}

impl Page {
    fn click(&self, id: &'static str, cx: &mut TestAppContext) {
        act(self.window, cx, |window, cx| window.click(id, cx));
    }

    fn pick(&self, picker: &'static str, option: &'static str, cx: &mut TestAppContext) {
        self.click(picker, cx);
        self.click(option, cx);
    }

    fn type_over(&self, field: &'static str, text: &str, cx: &mut TestAppContext) {
        act(self.window, cx, |window, cx| {
            window.click(field, cx);
            window.press("secondary-a", cx);
        });
        act(self.window, cx, |window, cx| window.input(text, cx));
    }

    fn value(&self, id: &'static str, cx: &mut TestAppContext) -> String {
        act(self.window, cx, |window, _| {
            window.find(id).value().unwrap_or_default().to_owned()
        })
    }

    fn checked(&self, id: &'static str, cx: &mut TestAppContext) -> Option<bool> {
        act(self.window, cx, |window, _| window.find(id).checked())
    }

    fn disabled(&self, id: &'static str, cx: &mut TestAppContext) -> bool {
        act(self.window, cx, |window, _| {
            window.find(id).disabled() == Some(true)
        })
    }

    fn error(&self, cx: &mut TestAppContext) -> Option<String> {
        act(self.window, cx, |window, _| {
            Some(window.try_find("settings-error")?.label()?.to_owned())
        })
    }

    fn fail_next(&self, error: &str) {
        self.backend
            .replies
            .borrow_mut()
            .push_back(Err(error.to_owned()));
    }

    fn settings(&self, cx: &mut TestAppContext) -> AppSettings {
        self.model
            .read_with(cx, |model, _| model.settings().clone())
    }

    /// The settings last sent to be saved, which must match the model.
    fn saved(&self, cx: &mut TestAppContext) -> AppSettings {
        let requests = self.backend.requests.borrow();
        let Some(Request::UpdateSettings(saved)) = requests.last() else {
            panic!("settings were not saved: {requests:?}");
        };
        assert_eq!(*saved, self.settings(cx));
        saved.clone()
    }
}

#[gpui_kit::test]
fn changes_the_theme(cx: &mut TestAppContext) {
    let page = open(cx);
    assert_eq!(page.value("theme", cx), "Follow system");
    page.pick("theme", "theme-2", cx);
    assert_eq!(page.saved(cx).theme, ThemePreference::Dark);
    assert_eq!(page.value("theme", cx), "Dark");
}

#[gpui_kit::test]
fn toggles_launching_at_login(cx: &mut TestAppContext) {
    let mut autostart = MockAutostart::new();
    autostart.expect_is_enabled().return_const(true);
    let mut calls = mockall::Sequence::new();
    for expected in [false, true] {
        autostart
            .expect_set_enabled()
            .withf(move |&enabled| enabled == expected)
            .once()
            .in_sequence(&mut calls)
            .returning(|_| Ok(()));
    }
    let page = open_with(Some(fixtures::snapshot()), autostart, cx);
    assert_eq!(page.checked("launch-at-login", cx), Some(true));
    page.click("launch-at-login", cx);
    assert_eq!(page.checked("launch-at-login", cx), Some(false));
    page.click("launch-at-login", cx);
    assert_eq!(page.checked("launch-at-login", cx), Some(true));
}

#[gpui_kit::test]
fn a_failed_autostart_change_is_reported_and_undone(cx: &mut TestAppContext) {
    let mut autostart = disabled_autostart();
    autostart
        .expect_set_enabled()
        .returning(|_| Err(io::Error::other("no autostart dir")));
    let page = open_with(Some(fixtures::snapshot()), autostart, cx);
    page.click("launch-at-login", cx);
    assert_eq!(
        page.error(cx).as_deref(),
        Some("failed to change autostart: no autostart dir")
    );
    assert_eq!(page.checked("launch-at-login", cx), Some(false));
}

#[gpui_kit::test]
fn updates_start_minimized_and_the_poll_interval(cx: &mut TestAppContext) {
    let page = open(cx);
    page.click("start-minimized", cx);
    assert!(page.saved(cx).start_minimized);
    assert_eq!(page.checked("start-minimized", cx), Some(true));

    assert_eq!(page.value("poll-interval", cx), "2000");
    page.type_over("poll-interval", "3000", cx);
    assert_eq!(page.saved(cx).poll_interval_ms, 3000);
    page.type_over("poll-interval", "99999", cx);
    assert_eq!(page.saved(cx).poll_interval_ms, 10_000);
    page.type_over("poll-interval", "1", cx);
    assert_eq!(page.saved(cx).poll_interval_ms, 500);
}

#[gpui_kit::test]
fn clicking_the_poll_interval_label_focuses_the_field(cx: &mut TestAppContext) {
    let page = open(cx);
    act(page.window, cx, |window, cx| {
        assert_eq!(window.find("poll-interval").focused(), Some(false));
        window.click_at("poll-interval-row", point(px(5.), px(16.)), cx);
        assert_eq!(window.find("poll-interval").focused(), Some(true));
    });
}

#[gpui_kit::test]
fn the_charged_percentage_is_editable_once_enabled(cx: &mut TestAppContext) {
    let page = open(cx);
    page.type_over("charged-percent", "85", cx);
    assert!(page.backend.requests.borrow().is_empty());
    assert_eq!(page.value("charged-percent", cx), "80");

    page.click("charged-threshold", cx);
    assert!(page.saved(cx).charged_threshold_enabled);

    for (typed, expected) in [("85", 85), ("150", 99), ("0", 1)] {
        page.type_over("charged-percent", typed, cx);
        assert_eq!(page.saved(cx).charged_threshold_percent, expected);
        assert_eq!(page.value("charged-percent", cx), typed);
    }
    act(page.window, cx, |window, cx| window.press("tab", cx));
    assert_eq!(page.value("charged-percent", cx), "1");
}

#[gpui_kit::test]
fn selects_and_clears_the_charging_strategy(cx: &mut TestAppContext) {
    let page = open(cx);
    assert_eq!(page.value("charging-strategy", cx), "Off (use default)");
    page.pick("charging-strategy", "charging-strategy-3", cx);
    assert_eq!(page.saved(cx).charging_strategy, "agile");
    page.pick("charging-strategy", "charging-strategy-0", cx);
    assert_eq!(page.saved(cx).charging_strategy, "");
}

#[gpui_kit::test]
fn assigns_roles_in_the_service_configuration(cx: &mut TestAppContext) {
    let page = open(cx);
    assert_eq!(page.value("default-strategy", cx), "quiet");
    assert_eq!(page.value("battery-strategy", cx), "Off (use default)");

    page.pick("default-strategy", "default-strategy-1", cx);
    page.pick("battery-strategy", "battery-strategy-3", cx);

    assert_eq!(
        *page.backend.requests.borrow(),
        [
            Request::AssignRole(Role::Default, "balanced".into()),
            Request::AssignRole(Role::Battery, "agile".into()),
        ]
    );
}

#[gpui_kit::test]
fn a_missing_charging_strategy_is_pointed_out(cx: &mut TestAppContext) {
    let page = open(cx);
    page.model.update(cx, |model, cx| {
        drop(model.update_settings(|settings| settings.charging_strategy = "gone".into(), cx));
    });
    cx.run_until_parked();
    assert_eq!(page.value("charging-strategy", cx), "gone (missing)");
}

#[gpui_kit::test]
fn a_rejected_role_is_reported_and_undone(cx: &mut TestAppContext) {
    let page = open(cx);
    page.fail_next("socket gone");
    page.pick("default-strategy", "default-strategy-1", cx);
    assert_eq!(page.error(cx).as_deref(), Some("socket gone"));
    assert_eq!(page.value("default-strategy", cx), "quiet");

    page.pick("default-strategy", "default-strategy-1", cx);
    assert_eq!(page.error(cx), None, "a new attempt clears the error");
}

#[gpui_kit::test]
fn settings_that_cannot_be_saved_are_reported(cx: &mut TestAppContext) {
    let page = open(cx);
    page.fail_next("disk full");
    page.click("start-minimized", cx);
    assert_eq!(page.error(cx).as_deref(), Some("disk full"));

    page.view.update(cx, SettingsPage::refresh);
    assert_eq!(page.error(cx), None, "reopening the page starts clean");
}

#[gpui_kit::test]
fn service_roles_need_a_known_configuration(cx: &mut TestAppContext) {
    let snapshot = fixtures::unavailable_snapshot();
    let page = open_with(Some(snapshot), disabled_autostart(), cx);
    assert!(page.disabled("default-strategy", cx));
    assert!(page.disabled("battery-strategy", cx));
    page.click("charging-strategy", cx);
    act(page.window, cx, |window, _| {
        assert!(window.try_find("charging-strategy-0").is_some());
        assert!(window.try_find("charging-strategy-1").is_none());
    });

    page.model
        .update(cx, |model, cx| model.record(fixtures::snapshot(), cx));
    assert!(!page.disabled("default-strategy", cx));
    assert_eq!(page.value("default-strategy", cx), "quiet");
}
