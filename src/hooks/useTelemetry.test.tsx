import { render, screen } from "@testing-library/react";
import { mockIPC } from "@tauri-apps/api/mocks";
import { describe, expect, it } from "vitest";
import { useTelemetry } from "./useTelemetry";
import { sampleTelemetry } from "../test/fixtures";

function Probe() {
  const telemetry = useTelemetry();
  return <span>{telemetry === null ? "loading" : (telemetry.state?.strategy ?? "none")}</span>;
}

describe("useTelemetry", () => {
  it("loads the initial snapshot over IPC", async () => {
    mockIPC((cmd) => {
      if (cmd === "get_telemetry") return sampleTelemetry();
      return undefined;
    });

    render(<Probe />);
    expect(await screen.findByText("quiet")).toBeInTheDocument();
  });

  it("stays in the loading state when IPC fails", () => {
    mockIPC((cmd) => {
      if (cmd === "get_telemetry") return Promise.reject(new Error("down"));
      return undefined;
    });

    render(<Probe />);
    expect(screen.getByText("loading")).toBeInTheDocument();
  });
});
