import { useState } from "react";
import type { TelemetrySnapshot } from "../lib/types";

/** Rolling per-metric history, oldest first. */
export interface TelemetryHistory {
  temperature: number[];
  effectiveTemperature: number[];
  speed: number[];
  rpm: number[];
}

const EMPTY: TelemetryHistory = {
  temperature: [],
  effectiveTemperature: [],
  speed: [],
  rpm: [],
};

/** Number of samples kept per metric (a few minutes at typical poll rates). */
export const HISTORY_LIMIT = 180;

const push = (values: number[], value: number): number[] =>
  [...values, value].slice(-HISTORY_LIMIT);

const average = (values: number[]): number =>
  values.length === 0 ? 0 : values.reduce((sum, v) => sum + v, 0) / values.length;

/**
 * Accumulates dashboard metric history from telemetry snapshots. Snapshots
 * without service state (probe errors) are skipped so the graphs do not dip
 * to zero on transient failures.
 */
export function useTelemetryHistory(snapshot: TelemetrySnapshot | null): TelemetryHistory {
  const [history, setHistory] = useState<TelemetryHistory>(EMPTY);
  const [lastSnapshot, setLastSnapshot] = useState<TelemetrySnapshot | null>(null);

  // Render-time state adjustment (the React-recommended pattern for deriving
  // state from props) so each snapshot is folded in exactly once.
  if (snapshot !== lastSnapshot) {
    setLastSnapshot(snapshot);
    const state = snapshot?.state ?? null;
    if (snapshot !== null && state !== null) {
      const fanRpms = snapshot.fanRpms;
      setHistory((current) => ({
        temperature: push(current.temperature, state.temperature),
        effectiveTemperature: push(current.effectiveTemperature, state.effectiveTemperature),
        speed: push(current.speed, state.speed),
        rpm: push(current.rpm, average(fanRpms)),
      }));
    }
  }

  return history;
}
