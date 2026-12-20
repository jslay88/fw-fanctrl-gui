use gpui_kit::base::Root;
use gpui_kit::component::theme::Theme;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{Decorations, Entity, TestAppContext, Tiling, WindowHandle};

use super::{AppView, Tab};
use crate::models::{fixtures, ProbeStatus, TelemetrySnapshot};
use crate::settings::ThemePreference;
use crate::ui::model::AppModel;
use crate::ui::testing::{self, act};

struct Shell {
    window: WindowHandle<Root>,
    view: Entity<AppView>,
    model: Entity<AppModel>,
}

fn open(snapshot: Option<TelemetrySnapshot>, cx: &mut TestAppContext) -> Shell {
    let (_, model) = testing::model_with(snapshot, cx);
    open_model(model, cx)
}

fn open_model(model: Entity<AppModel>, cx: &mut TestAppContext) -> Shell {
    let shown = model.clone();
    let (window, view) = testing::open(cx, |window, cx| AppView::new(shown, window, cx));
    Shell {
        window,
        view,
        model,
    }
}

impl Shell {
    fn tab(&self, cx: &mut TestAppContext) -> Tab {
        self.view.read_with(cx, |view, _| view.tab)
    }

    fn click(&self, id: &'static str, cx: &mut TestAppContext) {
        act(self.window, cx, |window, cx| window.click(id, cx));
    }

    fn press(&self, key: &str, cx: &mut TestAppContext) {
        act(self.window, cx, |window, cx| window.press(key, cx));
    }

    fn shows(&self, id: &'static str, cx: &mut TestAppContext) -> bool {
        act(self.window, cx, |window, _| window.try_find(id).is_some())
    }

    fn set_theme(&self, theme: ThemePreference, cx: &mut TestAppContext) {
        self.model.update(cx, |model, cx| {
            drop(model.update_settings(|settings| settings.theme = theme, cx));
        });
        cx.run_until_parked();
    }
}

fn is_dark(cx: &mut TestAppContext) -> bool {
    cx.update(|cx| Theme::global(cx).is_dark())
}

#[gpui_kit::test]
fn starts_on_the_dashboard_and_switches_pages(cx: &mut TestAppContext) {
    let shell = open(Some(fixtures::snapshot()), cx);
    assert_eq!(shell.tab(cx), Tab::Dashboard);

    for tab in Tab::ALL.into_iter().rev() {
        shell.click(tab.id(), cx);
        assert_eq!(shell.tab(cx), tab);
    }
}

#[gpui_kit::test]
fn tabs_work_from_the_keyboard(cx: &mut TestAppContext) {
    let shell = open(Some(fixtures::snapshot()), cx);
    shell.press("tab", cx);
    shell.press("tab", cx);
    assert_eq!(shell.tab(cx), Tab::Dashboard, "focus alone selects nothing");
    shell.press("enter", cx);
    assert_eq!(shell.tab(cx), Tab::Curves);

    shell.press("shift-tab", cx);
    shell.press("space", cx);
    assert_eq!(shell.tab(cx), Tab::Dashboard);
}

#[gpui_kit::test]
fn a_banner_links_to_the_service_page_while_unavailable(cx: &mut TestAppContext) {
    for probe in [
        ProbeStatus::ServiceDown,
        ProbeStatus::Unsupported,
        ProbeStatus::NotInstalled,
    ] {
        let snapshot = TelemetrySnapshot {
            probe,
            ..fixtures::unavailable_snapshot()
        };
        let shell = open(Some(snapshot), cx);
        assert!(shell.shows("unavailable", cx), "{probe:?}");

        shell.click("go-to-service", cx);
        assert_eq!(shell.tab(cx), Tab::Service);
        assert!(!shell.shows("unavailable", cx), "{probe:?}");
    }
}

#[gpui_kit::test]
fn the_banner_follows_the_service(cx: &mut TestAppContext) {
    let shell = open(None, cx);
    assert!(!shell.shows("unavailable", cx), "nothing is known yet");

    for (snapshot, expected) in [
        (fixtures::unavailable_snapshot(), true),
        (fixtures::snapshot(), false),
    ] {
        shell
            .model
            .update(cx, |model, cx| model.record(snapshot, cx));
        assert_eq!(shell.shows("unavailable", cx), expected);
    }
}

#[gpui_kit::test]
fn the_theme_follows_the_preference(cx: &mut TestAppContext) {
    let shell = open(Some(fixtures::snapshot()), cx);
    assert!(!is_dark(cx), "the test platform's system theme is light");

    shell.set_theme(ThemePreference::Dark, cx);
    assert!(is_dark(cx));
    shell.set_theme(ThemePreference::Light, cx);
    assert!(!is_dark(cx));
    shell.set_theme(ThemePreference::Dark, cx);
    shell.set_theme(ThemePreference::System, cx);
    assert!(!is_dark(cx));
}

#[gpui_kit::test]
fn the_saved_theme_applies_from_the_start(cx: &mut TestAppContext) {
    let (_, model) = testing::model_with(Some(fixtures::snapshot()), cx);
    model.update(cx, |model, cx| {
        drop(model.update_settings(|settings| settings.theme = ThemePreference::Dark, cx));
    });
    open_model(model, cx);
    assert!(is_dark(cx));
}

#[gpui_kit::test]
fn draws_a_title_bar_only_when_the_desktop_does_not(cx: &mut TestAppContext) {
    let shell = open(Some(fixtures::snapshot()), cx);
    assert!(!shell.shows("title-bar", cx));
    cx.simulate_window_decorations_change(
        shell.window.into(),
        Decorations::Client {
            tiling: Tiling::default(),
        },
    );
    assert!(shell.shows("title-bar", cx));
}

#[gpui_kit::test]
fn an_old_dashboard_error_is_gone_after_changing_tabs(cx: &mut TestAppContext) {
    let (backend, model) = testing::model_with(Some(fixtures::snapshot()), cx);
    let shell = open_model(model, cx);
    backend
        .replies
        .borrow_mut()
        .push_back(Err("nope".to_owned()));
    shell.click("toggle-control", cx);
    assert!(shell.shows("dashboard-error", cx));

    shell.click("tab-about", cx);
    shell.click("tab-dashboard", cx);
    assert!(!shell.shows("dashboard-error", cx));
}
