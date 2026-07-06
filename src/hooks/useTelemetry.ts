import { useEffect, useState } from "react";
import { api, onTelemetry } from "../lib/ipc";
import type { TelemetrySnapshot } from "../lib/types";

/**
 * Latest telemetry snapshot: fetched once on mount, then updated from the
 * backend poller's push events. `null` until the first snapshot arrives.
 */
export function useTelemetry(): TelemetrySnapshot | null {
  const [snapshot, setSnapshot] = useState<TelemetrySnapshot | null>(null);

  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | undefined;

    api
      .getTelemetry()
      .then((initial) => {
        if (!cancelled) setSnapshot((current) => current ?? initial);
      })
      .catch(() => {
        // The poller will deliver a snapshot shortly; nothing to do.
      });

    onTelemetry((next) => {
      setSnapshot(next);
    })
      .then((fn) => {
        if (cancelled) fn();
        else unlisten = fn;
      })
      .catch(() => {
        // Event system unavailable (tests); initial fetch still applies.
      });

    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);

  return snapshot;
}
