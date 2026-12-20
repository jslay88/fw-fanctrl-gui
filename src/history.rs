//! Rolling telemetry history behind the dashboard graphs.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

use crate::models::TelemetrySnapshot;

/// Samples kept per metric (a few minutes at typical poll rates).
pub const HISTORY_LIMIT: usize = 180;

/// Per-metric history, oldest first.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TelemetryHistory {
    pub temperature: VecDeque<f64>,
    pub effective_temperature: VecDeque<f64>,
    pub speed: VecDeque<f64>,
    pub rpm: VecDeque<f64>,
}

impl TelemetryHistory {
    /// Folds in a snapshot. Snapshots without service state are skipped so the
    /// graphs do not dip to zero on transient failures.
    pub fn record(&mut self, snapshot: &TelemetrySnapshot) {
        let Some(state) = &snapshot.state else {
            return;
        };
        push(&mut self.temperature, state.temperature);
        push(&mut self.effective_temperature, state.effective_temperature);
        push(&mut self.speed, state.speed);
        push(&mut self.rpm, average(&snapshot.fan_rpms));
    }
}

fn push(values: &mut VecDeque<f64>, value: f64) {
    if values.len() == HISTORY_LIMIT {
        values.pop_front();
    }
    values.push_back(value);
}

fn average(rpms: &[u32]) -> f64 {
    let Ok(count) = u32::try_from(rpms.len()) else {
        return 0.0;
    };
    if count == 0 {
        return 0.0;
    }
    rpms.iter().copied().map(f64::from).sum::<f64>() / f64::from(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::fixtures;

    #[test]
    fn records_each_metric_and_averages_rpm() {
        let mut history = TelemetryHistory::default();
        history.record(&fixtures::snapshot());
        assert_eq!(history.temperature, [55.0]);
        assert_eq!(history.effective_temperature, [54.0]);
        assert_eq!(history.speed, [20.0]);
        assert_eq!(history.rpm, [2100.0]);
    }

    #[test]
    fn skips_snapshots_without_state() {
        let mut history = TelemetryHistory::default();
        history.record(&fixtures::unavailable_snapshot());
        assert_eq!(history, TelemetryHistory::default());
    }

    #[test]
    fn drops_the_oldest_samples_past_the_limit() {
        let mut history = TelemetryHistory::default();
        let mut snapshot = fixtures::snapshot();
        for i in 0..=HISTORY_LIMIT {
            snapshot.state.as_mut().unwrap().temperature = f64::from(u32::try_from(i).unwrap());
            history.record(&snapshot);
        }
        assert_eq!(history.temperature.len(), HISTORY_LIMIT);
        assert_eq!(history.temperature.front(), Some(&1.0));
    }
}
