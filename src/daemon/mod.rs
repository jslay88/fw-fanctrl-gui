//! The long-lived tray process: telemetry poller, settings, tray icon, and the
//! socket that windows attach to.

mod connection;
mod legacy;
mod process;
mod window;

#[cfg(test)]
pub(crate) mod testing;
#[cfg(test)]
mod tests;

pub use process::{run, WINDOW_ARG};

use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

use crate::core::AppCore;
use crate::history::TelemetryHistory;
use crate::ipc::{Display, Reply, Request, RequestResult, SavedDraft, ServerMessage};
use crate::models::TelemetrySnapshot;
use crate::settings::{AppSettings, SettingsStore, MAX_POLL_INTERVAL_MS, MIN_POLL_INTERVAL_MS};
use crate::tray::TrayHandle;
use window::{WindowLauncher, WindowProcess};

type Job = Box<dyn FnOnce() + Send>;

/// State a window needs on attach, plus the attached windows. Guarded by one
/// lock so a window never misses or double-counts a snapshot while attaching.
#[derive(Default)]
struct Hub {
    history: TelemetryHistory,
    snapshot: Option<TelemetrySnapshot>,
    draft: Option<Box<SavedDraft>>,
    windows: Vec<mpsc::Sender<ServerMessage>>,
}

impl Hub {
    /// Queues a message for every window, forgetting the disconnected ones.
    fn send(&mut self, message: &ServerMessage) {
        self.windows
            .retain(|window| window.send(message.clone()).is_ok());
    }
}

/// Shared state of the tray process.
///
/// Locks are only held for bookkeeping, never across socket writes or service
/// calls. The one nested pair is `window`, then `hub`.
pub struct Daemon {
    core: Arc<AppCore>,
    store: SettingsStore,
    settings: Mutex<AppSettings>,
    hub: Mutex<Hub>,
    launcher: Box<dyn WindowLauncher>,
    /// Where the latest launch came from; `None` for this process's display.
    display: Mutex<Option<Display>>,
    window: Mutex<WindowProcess>,
    tray: Mutex<Option<TrayHandle>>,
    jobs: mpsc::Sender<Job>,
    refresh: mpsc::Sender<()>,
    refreshes: Mutex<mpsc::Receiver<()>>,
    quit: mpsc::Sender<()>,
}

impl Daemon {
    /// Loads settings and starts applying the charging options to `core`.
    /// [`Self::quit`] is reported on `quit`.
    fn new(
        core: Arc<AppCore>,
        store: SettingsStore,
        launcher: Box<dyn WindowLauncher>,
        quit: mpsc::Sender<()>,
    ) -> Arc<Self> {
        let (jobs, queue) = mpsc::channel::<Job>();
        std::thread::spawn(move || queue.into_iter().for_each(|job| job()));
        let (refresh, refreshes) = mpsc::channel();

        let daemon = Arc::new(Self {
            core,
            settings: Mutex::new(store.load()),
            store,
            hub: Mutex::default(),
            launcher,
            display: Mutex::default(),
            window: Mutex::default(),
            tray: Mutex::default(),
            jobs,
            refresh,
            refreshes: Mutex::new(refreshes),
            quit,
        });
        let starting = Arc::clone(&daemon);
        daemon.enqueue(move || {
            let settings = starting.settings();
            // Threshold first, so a battery already at its limit does not flip to
            // the charging strategy and back. Failures mean the service is down.
            let _ = starting
                .core
                .set_charged_threshold(settings.charged_threshold());
            let _ = starting
                .core
                .set_charging_strategy(settings.charging_strategy());
        });
        daemon
    }

    pub fn settings(&self) -> AppSettings {
        self.settings.lock().unwrap().clone()
    }

    /// Asks the process to exit. Windows follow when their connection ends.
    pub fn quit(&self) {
        let _ = self.quit.send(());
    }

    /// Samples at the configured interval, or sooner when asked to refresh.
    fn poll(&self) {
        let refreshes = self.refreshes.lock().unwrap();
        loop {
            self.tick();
            let interval = self
                .settings()
                .poll_interval_ms
                .clamp(MIN_POLL_INTERVAL_MS, MAX_POLL_INTERVAL_MS);
            let _ = refreshes.recv_timeout(Duration::from_millis(interval));
            // The next sample answers every refresh requested before it.
            while refreshes.try_recv().is_ok() {}
        }
    }

    /// Takes one sample and sends it to the windows and the tray.
    fn tick(&self) {
        self.core.power_tick();
        let snapshot = self.core.telemetry();
        {
            let mut hub = self.hub.lock().unwrap();
            hub.history.record(&snapshot);
            hub.snapshot = Some(snapshot.clone());
            hub.send(&ServerMessage::Telemetry(Box::new(snapshot.clone())));
        }
        if let Some(tray) = self.tray.lock().unwrap().as_mut() {
            tray.sync(&snapshot);
        }
    }

    fn enqueue(&self, job: impl FnOnce() + Send + 'static) {
        let _ = self.jobs.send(Box::new(job));
    }

    /// Performs a request in the background and passes the outcome to `done`.
    ///
    /// Requests run in submission order, so the last of several quick changes
    /// wins. Service unit requests run on the side instead, because a polkit
    /// dialog can keep them waiting indefinitely.
    pub fn submit(
        self: &Arc<Self>,
        request: Request,
        done: impl FnOnce(RequestResult) + Send + 'static,
    ) {
        let on_the_side = matches!(request, Request::ServiceAction(_) | Request::ServiceStatus);
        let daemon = Arc::clone(self);
        let job = move || done(daemon.handle(request));
        if on_the_side {
            std::thread::spawn(job);
        } else {
            self.enqueue(job);
        }
    }

    /// Performs a request and, when it may have changed what is displayed,
    /// triggers an immediate sample instead of waiting for the next poll.
    fn handle(&self, request: Request) -> RequestResult {
        let result = match request {
            Request::SetStrategy(name) => self.core.set_strategy(&name),
            Request::ResetStrategy => self.core.reset_strategy(),
            Request::Pause => self.core.pause(),
            Request::Resume => self.core.resume(),
            Request::ApplyConfig(config) => self.core.apply_config(&config),
            Request::AssignRole(role, name) => self.core.assign_role(role, &name),
            Request::ServiceAction(action) => self.core.service_action(action),
            Request::ServiceStatus => {
                return self
                    .core
                    .service_status()
                    .map(Reply::ServiceStatus)
                    .map_err(|error| error.to_string());
            }
            Request::UpdateSettings(settings) => {
                return self.update_settings(&settings).map(|()| Reply::Done);
            }
        };
        result.map_err(|error| error.to_string())?;
        let _ = self.refresh.send(());
        Ok(Reply::Done)
    }

    /// Persists settings and applies the ones that changed. Every step runs
    /// even if an earlier one fails, since a retry would no longer see a change.
    fn update_settings(&self, next: &AppSettings) -> Result<(), String> {
        let previous = std::mem::replace(&mut *self.settings.lock().unwrap(), next.clone());
        let saved = self.store.save(next);

        let mut threshold = Ok(());
        if next.charged_threshold() != previous.charged_threshold() {
            threshold = self.core.set_charged_threshold(next.charged_threshold());
        }
        let mut strategy = Ok(());
        if next.charging_strategy() != previous.charging_strategy() {
            strategy = self.core.set_charging_strategy(next.charging_strategy());
        }
        let _ = self.refresh.send(());

        saved.map_err(|error| format!("failed to save settings: {error}"))?;
        threshold.and(strategy).map_err(|error| error.to_string())
    }
}
