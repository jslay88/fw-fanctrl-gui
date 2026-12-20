//! Fixtures for UI tests: a scripted backend and synchronous test windows.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use futures::future::BoxFuture;
use futures::FutureExt;
use gpui_kit::base::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{App, AppContext, Context, Entity, Render, TestAppContext, Window, WindowHandle};

use super::model::AppModel;
use crate::history::TelemetryHistory;
use crate::ipc::{Backend, Reply, Request, RequestResult, SavedDraft, Welcome};
use crate::models::{fixtures, TelemetrySnapshot};
use crate::settings::AppSettings;

/// Records requests and answers with queued replies, then `Reply::Done`.
#[derive(Default)]
pub struct FakeBackend {
    pub requests: RefCell<Vec<Request>>,
    pub replies: RefCell<VecDeque<RequestResult>>,
    /// What the tray process would pass to the next window.
    pub draft: RefCell<Option<SavedDraft>>,
}

impl Backend for FakeBackend {
    fn request(&self, request: Request) -> BoxFuture<'static, RequestResult> {
        self.requests.borrow_mut().push(request);
        let reply = self
            .replies
            .borrow_mut()
            .pop_front()
            .unwrap_or(Ok(Reply::Done));
        futures::future::ready(reply).boxed()
    }

    fn keep_draft(&self, draft: Option<SavedDraft>) {
        *self.draft.borrow_mut() = draft;
    }
}

/// Initializes GPUI and creates a model showing `snapshot`.
pub fn model_with(
    snapshot: Option<TelemetrySnapshot>,
    cx: &mut TestAppContext,
) -> (Rc<FakeBackend>, Entity<AppModel>) {
    let backend = Rc::new(FakeBackend::default());
    let mut history = TelemetryHistory::default();
    if let Some(snapshot) = &snapshot {
        history.record(snapshot);
    }
    let welcome = Welcome {
        settings: AppSettings::default(),
        history,
        snapshot,
        draft: None,
    };
    let model = cx.update(|cx| {
        gpui_kit::init(cx);
        AppModel::new(Rc::clone(&backend) as Rc<dyn Backend>, welcome, cx)
    });
    (backend, model)
}

/// [`model_with`] the standard healthy snapshot.
pub fn model(cx: &mut TestAppContext) -> (Rc<FakeBackend>, Entity<AppModel>) {
    model_with(Some(fixtures::snapshot()), cx)
}

/// Opens a 1200x980 window around the built view.
pub fn open<V: Render>(
    cx: &mut TestAppContext,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<V>,
) -> (WindowHandle<Root>, Entity<V>) {
    let mut content = None;
    let window = cx.open_window(
        gpui_kit::size(gpui_kit::px(1200.), gpui_kit::px(980.)),
        |window: &mut Window, cx: &mut Context<Root>| {
            let view = build(window, cx);
            content = Some(view.clone());
            Root::new(view, window, cx)
        },
    );
    // Focus events are only reported for the active window.
    act(window, cx, |window, _| window.activate_window());
    (window, content.expect("the window ran its builder"))
}

/// Draws a frame, runs `action` in the window, and lets everything it started
/// settle.
pub fn act<R>(
    window: WindowHandle<Root>,
    cx: &mut TestAppContext,
    action: impl FnOnce(&mut Window, &mut App) -> R,
) -> R {
    // Not `window.update`: that borrows the root view, which drawing needs.
    let result = cx
        .update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            let result = action(window, cx);
            // Focus changes are reported while drawing.
            window.render_frame(cx);
            result
        })
        .expect("the window is open");
    cx.run_until_parked();
    result
}
