//! Window-side application state shared by every page.

use std::rc::Rc;

use futures::future::BoxFuture;
use gpui_kit::{App, AppContext, Context, Entity};

use crate::history::TelemetryHistory;
use crate::ipc::{Backend, Request, RequestResult, SavedDraft, Welcome};
use crate::models::{FanctrlConfig, FanctrlState, TelemetrySnapshot};
use crate::settings::AppSettings;

/// Latest telemetry, history, and settings. Pages observe this entity; it
/// notifies on every snapshot and settings change.
pub struct AppModel {
    backend: Rc<dyn Backend>,
    settings: AppSettings,
    history: TelemetryHistory,
    snapshot: Option<TelemetrySnapshot>,
    /// Unsaved edits as last handed to the tray process.
    draft: Option<SavedDraft>,
}

impl AppModel {
    pub fn new(backend: Rc<dyn Backend>, welcome: Welcome, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self {
            backend,
            settings: welcome.settings,
            history: welcome.history,
            snapshot: welcome.snapshot,
            draft: welcome.draft.map(|draft| *draft),
        })
    }

    pub fn settings(&self) -> &AppSettings {
        &self.settings
    }

    pub fn history(&self) -> &TelemetryHistory {
        &self.history
    }

    pub fn snapshot(&self) -> Option<&TelemetrySnapshot> {
        self.snapshot.as_ref()
    }

    /// Live service state; `None` while the service is unavailable.
    pub fn state(&self) -> Option<&FanctrlState> {
        self.snapshot.as_ref()?.state.as_ref()
    }

    /// The configuration the service is currently running.
    pub fn config(&self) -> Option<&FanctrlConfig> {
        Some(&self.state()?.configuration.data)
    }

    pub fn record(&mut self, snapshot: TelemetrySnapshot, cx: &mut Context<Self>) {
        self.history.record(&snapshot);
        self.snapshot = Some(snapshot);
        cx.notify();
    }

    /// Sends a request to the tray process. The request is sent immediately;
    /// the future only delivers the outcome.
    pub fn request(&self, request: Request) -> BoxFuture<'static, RequestResult> {
        self.backend.request(request)
    }

    /// Unsaved edits, which a previous window may have left.
    pub fn draft(&self) -> Option<&SavedDraft> {
        self.draft.as_ref()
    }

    /// Keeps unsaved edits beyond the life of this window.
    pub fn keep_draft(&mut self, draft: Option<SavedDraft>) {
        if self.draft != draft {
            self.draft.clone_from(&draft);
            self.backend.keep_draft(draft);
        }
    }

    /// Edits settings. The change applies locally right away and is persisted
    /// and acted on by the tray process; await the future to surface errors.
    pub fn update_settings(
        &mut self,
        edit: impl FnOnce(&mut AppSettings),
        cx: &mut Context<Self>,
    ) -> BoxFuture<'static, RequestResult> {
        edit(&mut self.settings);
        cx.notify();
        self.request(Request::UpdateSettings(self.settings.clone()))
    }
}
