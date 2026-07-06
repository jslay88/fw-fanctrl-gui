import { renderHook } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { HISTORY_LIMIT, useTelemetryHistory } from "./useTelemetryHistory";
import { sampleTelemetry } from "../test/fixtures";
import type { TelemetrySnapshot } from "../lib/types";

describe("useTelemetryHistory", () => {
  it("starts empty and appends one sample per snapshot", () => {
    const { result, rerender } = renderHook(
      ({ snapshot }: { snapshot: TelemetrySnapshot | null }) => useTelemetryHistory(snapshot),
      { initialProps: { snapshot: null as TelemetrySnapshot | null } },
    );
    expect(result.current.temperature).toEqual([]);

    rerender({ snapshot: sampleTelemetry() });
    expect(result.current.temperature).toEqual([55]);
    expect(result.current.speed).toEqual([20]);
    expect(result.current.rpm).toEqual([2450]);
  });

  it("skips snapshots without service state", () => {
    const { result, rerender } = renderHook(
      ({ snapshot }: { snapshot: TelemetrySnapshot | null }) => useTelemetryHistory(snapshot),
      { initialProps: { snapshot: sampleTelemetry() } },
    );

    rerender({ snapshot: sampleTelemetry({ state: null, probe: "service-down" }) });
    expect(result.current.temperature).toEqual([55]);
  });

  it("caps history at the rolling limit", () => {
    const { result, rerender } = renderHook(
      ({ snapshot }: { snapshot: TelemetrySnapshot | null }) => useTelemetryHistory(snapshot),
      { initialProps: { snapshot: null as TelemetrySnapshot | null } },
    );

    for (let i = 0; i < HISTORY_LIMIT + 5; i++) {
      rerender({ snapshot: sampleTelemetry() });
    }
    expect(result.current.temperature.length).toBeLessThanOrEqual(HISTORY_LIMIT);
  });
});
