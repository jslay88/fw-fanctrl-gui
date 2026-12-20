use std::cell::RefCell;
use std::rc::Rc;

use futures::channel::oneshot;
use futures::future::BoxFuture;
use futures::FutureExt;
use gpui_kit::base::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, Entity, TestAppContext, WindowHandle};

use super::{ServicePage, UPSTREAM_URL};
use crate::ipc::{Backend, Reply, Request, RequestResult, SavedDraft, Welcome};
use crate::models::{fixtures, ProbeStatus, ServiceStatus, TelemetrySnapshot};
use crate::systemd::UnitAction;
use crate::ui::model::AppModel;
use crate::ui::testing::{self, act};

/// Holds every request until the test answers it.
#[derive(Default)]
struct PendingBackend(RefCell<Vec<(Request, oneshot::Sender<RequestResult>)>>);

impl Backend for PendingBackend {
    fn request(&self, request: Request) -> BoxFuture<'static, RequestResult> {
        let (sender, receiver) = oneshot::channel();
        self.0.borrow_mut().push((request, sender));
        receiver.map(|result| result.expect("answered")).boxed()
    }

    fn keep_draft(&self, _: Option<SavedDraft>) {}
}

struct Page {
    backend: Rc<PendingBackend>,
    window: WindowHandle<Root>,
    view: Entity<ServicePage>,
}

/// Opens the page with its first status query waiting for an answer.
fn open(probe: ProbeStatus, cx: &mut TestAppContext) -> Page {
    let backend = Rc::new(PendingBackend::default());
    let welcome = Welcome {
        snapshot: Some(TelemetrySnapshot {
            probe,
            ..fixtures::snapshot()
        }),
        ..Welcome::default()
    };
    let model = cx.update(|cx| {
        gpui_kit::init(cx);
        AppModel::new(Rc::clone(&backend) as _, welcome, cx)
    });
    let (window, view) = testing::open(cx, |window, cx| {
        cx.new(|cx| ServicePage::new(model, window, cx))
    });
    let page = Page {
        backend,
        window,
        view,
    };
    page.refresh(cx);
    page
}

fn open_with(active: &str, enabled: &str, cx: &mut TestAppContext) -> Page {
    let page = open(ProbeStatus::Ready, cx);
    page.answer_status(active, enabled, cx);
    page
}

impl Page {
    fn refresh(&self, cx: &mut TestAppContext) {
        self.view.update(cx, ServicePage::refresh);
        cx.run_until_parked();
    }

    /// Answers the oldest waiting request and returns it.
    fn answer(&self, result: RequestResult, cx: &mut TestAppContext) -> Request {
        let (request, sender) = self.backend.0.borrow_mut().remove(0);
        // A superseded query no longer listens.
        let _ = sender.send(result);
        cx.run_until_parked();
        request
    }

    fn answer_status(&self, active: &str, enabled: &str, cx: &mut TestAppContext) {
        let status = ServiceStatus {
            active_state: active.to_owned(),
            enabled_state: enabled.to_owned(),
        };
        let request = self.answer(Ok(Reply::ServiceStatus(status)), cx);
        assert_eq!(request, Request::ServiceStatus);
    }

    fn click(&self, id: &'static str, cx: &mut TestAppContext) {
        act(self.window, cx, |window, cx| window.click(id, cx));
    }

    fn label(&self, id: &'static str, cx: &mut TestAppContext) -> Option<String> {
        act(self.window, cx, |window, _| {
            Some(window.try_find(id)?.label()?.to_owned())
        })
    }

    fn shows(&self, id: &'static str, cx: &mut TestAppContext) -> bool {
        act(self.window, cx, |window, _| window.try_find(id).is_some())
    }

    fn idle(&self) -> bool {
        self.backend.0.borrow().is_empty()
    }
}

#[gpui_kit::test]
fn offers_the_actions_that_fit_the_status(cx: &mut TestAppContext) {
    let page = open(ProbeStatus::Ready, cx);
    assert_eq!(page.label("state", cx), None, "nothing is known yet");

    page.answer_status("active", "enabled", cx);
    assert_eq!(page.label("state", cx).as_deref(), Some("State: active"));
    assert_eq!(
        page.label("startup", cx).as_deref(),
        Some("Startup: enabled")
    );
    for (id, shown) in [
        ("stop", true),
        ("disable", true),
        ("restart", true),
        ("start", false),
        ("enable", false),
        ("service-stopped", false),
    ] {
        assert_eq!(page.shows(id, cx), shown, "{id}");
    }

    page.click("refresh-status", cx);
    page.answer_status("inactive", "disabled", cx);
    assert_eq!(page.label("state", cx).as_deref(), Some("State: inactive"));
    for (id, shown) in [
        ("stop", false),
        ("disable", false),
        ("start", true),
        ("enable", true),
        ("service-stopped", true),
    ] {
        assert_eq!(page.shows(id, cx), shown, "{id}");
    }
}

#[gpui_kit::test]
fn an_action_waits_for_authorization_and_refreshes(cx: &mut TestAppContext) {
    let page = open_with("active", "enabled", cx);

    page.click("stop", cx);
    let waiting = Some("Waiting for authorization...");
    assert_eq!(page.label("stop", cx).as_deref(), waiting);
    assert_eq!(
        page.label("restart", cx).as_deref(),
        Some("Restart service")
    );
    for id in ["restart", "disable", "refresh-status"] {
        page.click(id, cx);
    }
    assert_eq!(page.backend.0.borrow().len(), 1, "buttons are disabled");

    let request = page.answer(Ok(Reply::Done), cx);
    assert_eq!(request, Request::ServiceAction(UnitAction::Stop));
    page.answer_status("inactive", "enabled", cx);
    assert_eq!(page.label("start", cx).as_deref(), Some("Start service"));
    assert!(page.idle());
}

#[gpui_kit::test]
fn every_button_sends_its_action(cx: &mut TestAppContext) {
    let page = open_with("inactive", "disabled", cx);
    for (id, action, active, enabled) in [
        ("start", UnitAction::Start, "active", "disabled"),
        ("enable", UnitAction::Enable, "active", "enabled"),
        ("restart", UnitAction::Restart, "active", "enabled"),
        ("disable", UnitAction::Disable, "active", "disabled"),
        ("stop", UnitAction::Stop, "inactive", "disabled"),
    ] {
        page.click(id, cx);
        let request = page.answer(Ok(Reply::Done), cx);
        assert_eq!(request, Request::ServiceAction(action));
        page.answer_status(active, enabled, cx);
    }
}

#[gpui_kit::test]
fn a_failed_action_is_shown_until_the_page_is_reopened(cx: &mut TestAppContext) {
    let page = open_with("active", "enabled", cx);
    page.click("restart", cx);
    let error = "Interactive authentication required";
    page.answer(Err(error.to_owned()), cx);
    page.answer_status("active", "enabled", cx);
    assert_eq!(page.label("service-error", cx).as_deref(), Some(error));

    page.refresh(cx);
    assert!(!page.shows("service-error", cx));
}

#[gpui_kit::test]
fn a_failed_status_query_is_shown(cx: &mut TestAppContext) {
    let page = open(ProbeStatus::Ready, cx);
    page.answer(Err("failed to run systemctl".to_owned()), cx);
    assert_eq!(
        page.label("service-error", cx).as_deref(),
        Some("failed to run systemctl")
    );
    assert_eq!(page.label("state", cx), None);
}

#[gpui_kit::test]
fn only_the_latest_status_query_counts(cx: &mut TestAppContext) {
    let page = open(ProbeStatus::Ready, cx);
    page.refresh(cx);
    let (_, newer) = page.backend.0.borrow_mut().pop().unwrap();
    let status = ServiceStatus {
        active_state: "active".to_owned(),
        enabled_state: "enabled".to_owned(),
    };
    newer.send(Ok(Reply::ServiceStatus(status))).unwrap();
    cx.run_until_parked();

    page.answer_status("inactive", "disabled", cx);
    assert_eq!(page.label("state", cx).as_deref(), Some("State: active"));
}

#[gpui_kit::test]
fn guides_installation_when_fw_fanctrl_is_missing(cx: &mut TestAppContext) {
    let page = open(ProbeStatus::NotInstalled, cx);
    assert!(page.shows("not-installed", cx));
    page.click("upstream", cx);
    assert_eq!(cx.opened_url().as_deref(), Some(UPSTREAM_URL));
}

#[gpui_kit::test]
fn warns_about_unsupported_versions(cx: &mut TestAppContext) {
    let page = open(ProbeStatus::Unsupported, cx);
    assert!(page.shows("unsupported", cx));
    assert!(!page.shows("not-installed", cx));
}
