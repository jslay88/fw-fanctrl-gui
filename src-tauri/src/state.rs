//! Background telemetry poller.
//!
//! Periodically snapshots the fw-fanctrl state and emits it to the frontend as
//! the `telemetry` event; the tray syncs from the same snapshot.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tauri::{AppHandle, Emitter};

use crate::core::AppCore;

/// Event name carrying [`crate::models::TelemetrySnapshot`] payloads.
pub const TELEMETRY_EVENT: &str = "telemetry";

const DEFAULT_INTERVAL_MS: u64 = 2000;
const MIN_INTERVAL_MS: u64 = 500;

/// Shared, adjustable poll interval.
pub struct PollInterval(AtomicU64);

impl PollInterval {
    pub fn new() -> Self {
        Self(AtomicU64::new(DEFAULT_INTERVAL_MS))
    }

    pub fn get(&self) -> u64 {
        self.0.load(Ordering::Relaxed)
    }

    pub fn set(&self, ms: u64) {
        self.0.store(ms.max(MIN_INTERVAL_MS), Ordering::Relaxed);
    }
}

impl Default for PollInterval {
    fn default() -> Self {
        Self::new()
    }
}

/// Spawns the poll loop on a dedicated thread for the app's lifetime.
pub fn spawn_poller(app: AppHandle, core: Arc<AppCore>, interval: Arc<PollInterval>) {
    std::thread::spawn(move || loop {
        core.power_tick();
        let snapshot = core.telemetry();
        let _ = app.emit(TELEMETRY_EVENT, &snapshot);
        crate::tray::sync(&app, &snapshot);
        std::thread::sleep(Duration::from_millis(interval.get()));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn poll_interval_clamps_to_minimum() {
        let interval = PollInterval::new();
        assert_eq!(interval.get(), DEFAULT_INTERVAL_MS);
        interval.set(100);
        assert_eq!(interval.get(), MIN_INTERVAL_MS);
        interval.set(5000);
        assert_eq!(interval.get(), 5000);
    }
}
