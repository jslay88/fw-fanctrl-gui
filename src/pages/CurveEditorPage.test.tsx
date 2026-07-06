import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { describe, expect, it, vi } from "vitest";
import { CurveEditorPage } from "./CurveEditorPage";
import { sampleConfig, sampleTelemetry } from "../test/fixtures";
import type { FanctrlConfig } from "../lib/types";

describe("CurveEditorPage", () => {
  it("shows a waiting state without telemetry", () => {
    render(<CurveEditorPage telemetry={null} chargingStrategy="" onSetCharging={vi.fn()} />);
    expect(screen.getByText(/waiting for the fw-fanctrl service/i)).toBeInTheDocument();
  });

  it("renders the default strategy from the service config", () => {
    render(
      <CurveEditorPage telemetry={sampleTelemetry()} chargingStrategy="" onSetCharging={vi.fn()} />,
    );
    expect(screen.getByRole("img", { name: /fan curve editor/i })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /apply configuration/i })).toBeDisabled();
  });

  it("enables apply after an edit and sends the config over IPC", async () => {
    const applied: FanctrlConfig[] = [];
    mockIPC((cmd, args) => {
      if (cmd === "apply_config") {
        applied.push((args as { config: FanctrlConfig }).config);
        return undefined;
      }
      return undefined;
    });

    render(
      <CurveEditorPage telemetry={sampleTelemetry()} chargingStrategy="" onSetCharging={vi.fn()} />,
    );
    const frequency = screen.getByLabelText(/update frequency/i);
    await userEvent.clear(frequency);
    await userEvent.type(frequency, "7");

    const apply = screen.getByRole("button", { name: /apply configuration/i });
    expect(apply).toBeEnabled();
    await userEvent.click(apply);

    await waitFor(() => {
      expect(applied).toHaveLength(1);
    });
    expect(applied[0].strategies.quiet.fanSpeedUpdateFrequency).toBe(7);
    expect(screen.getByRole("button", { name: /apply configuration/i })).toBeDisabled();
  });

  it("shows backend errors from a failed apply", async () => {
    mockIPC((cmd) => {
      if (cmd === "apply_config") {
        return Promise.reject(new Error("invalid configuration: boom"));
      }
      return undefined;
    });

    render(
      <CurveEditorPage telemetry={sampleTelemetry()} chargingStrategy="" onSetCharging={vi.fn()} />,
    );
    const frequency = screen.getByLabelText(/update frequency/i);
    await userEvent.clear(frequency);
    await userEvent.type(frequency, "9");
    await userEvent.click(screen.getByRole("button", { name: /apply configuration/i }));

    expect(await screen.findByRole("alert")).toHaveTextContent(/invalid configuration/);
  });

  it("reverts edits back to the baseline", async () => {
    render(
      <CurveEditorPage telemetry={sampleTelemetry()} chargingStrategy="" onSetCharging={vi.fn()} />,
    );
    const frequency = screen.getByLabelText(/update frequency/i);
    await userEvent.clear(frequency);
    await userEvent.type(frequency, "9");
    expect(screen.getByText(/unsaved changes/i)).toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: "Revert" }));
    expect(screen.queryByText(/unsaved changes/i)).not.toBeInTheDocument();
    expect(screen.getByLabelText(/update frequency/i)).toHaveValue(3);
  });

  it("warns about external changes while editing and reloads on request", async () => {
    const { rerender } = render(
      <CurveEditorPage telemetry={sampleTelemetry()} chargingStrategy="" onSetCharging={vi.fn()} />,
    );
    const frequency = screen.getByLabelText(/update frequency/i);
    await userEvent.clear(frequency);
    await userEvent.type(frequency, "9");

    const changed = sampleTelemetry();
    changed.state!.configuration.data = {
      ...sampleConfig(),
      defaultStrategy: "medium",
    };
    rerender(<CurveEditorPage telemetry={changed} chargingStrategy="" onSetCharging={vi.fn()} />);

    expect(screen.getByText(/changed outside this editor/i)).toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: /discard my edits and reload/i }));
    expect(screen.queryByText(/changed outside this editor/i)).not.toBeInTheDocument();
    expect(screen.getByLabelText(/update frequency/i)).toHaveValue(3);
  });

  it("follows service config updates when there are no local edits", () => {
    const { rerender } = render(
      <CurveEditorPage telemetry={sampleTelemetry()} chargingStrategy="" onSetCharging={vi.fn()} />,
    );

    const changed = sampleTelemetry();
    changed.state!.configuration.data.strategies.quiet.fanSpeedUpdateFrequency = 8;
    rerender(<CurveEditorPage telemetry={changed} chargingStrategy="" onSetCharging={vi.fn()} />);

    expect(screen.getByLabelText(/update frequency/i)).toHaveValue(8);
    expect(screen.queryByText(/changed outside this editor/i)).not.toBeInTheDocument();
  });

  it("surfaces curve warnings for risky curves", () => {
    const telemetry = sampleTelemetry();
    telemetry.state!.configuration.data.strategies.quiet.speedCurve = [
      { temp: 0, speed: 0 },
      { temp: 100, speed: 20 },
    ];
    render(<CurveEditorPage telemetry={telemetry} chargingStrategy="" onSetCharging={vi.fn()} />);
    expect(screen.getByText(/may overheat/i)).toBeInTheDocument();
  });

  it("imports a strategy file into the draft", async () => {
    mockIPC((cmd) => {
      if (cmd === "open_json_file") {
        return JSON.stringify({
          format: "fw-fanctrl-gui/strategy",
          name: "imported",
          strategy: { speedCurve: [{ temp: 0, speed: 10 }] },
        });
      }
      return undefined;
    });

    render(
      <CurveEditorPage telemetry={sampleTelemetry()} chargingStrategy="" onSetCharging={vi.fn()} />,
    );
    await userEvent.click(screen.getByRole("button", { name: "Import..." }));

    expect(await screen.findByRole("button", { name: /imported/ })).toBeInTheDocument();
    expect(screen.getByText(/unsaved changes/i)).toBeInTheDocument();
  });

  it("surfaces import errors without changing the draft", async () => {
    mockIPC((cmd) => (cmd === "open_json_file" ? "not json" : undefined));

    render(
      <CurveEditorPage telemetry={sampleTelemetry()} chargingStrategy="" onSetCharging={vi.fn()} />,
    );
    await userEvent.click(screen.getByRole("button", { name: "Import..." }));

    expect(await screen.findByRole("alert")).toHaveTextContent(/not valid JSON/);
    expect(screen.queryByText(/unsaved changes/i)).not.toBeInTheDocument();
  });

  it("exports the selected strategy through the save dialog", async () => {
    const saved: { suggestedName: string; contents: string }[] = [];
    mockIPC((cmd, args) => {
      if (cmd === "save_json_file") {
        saved.push(args as { suggestedName: string; contents: string });
        return true;
      }
      return undefined;
    });

    render(
      <CurveEditorPage telemetry={sampleTelemetry()} chargingStrategy="" onSetCharging={vi.fn()} />,
    );
    await userEvent.click(screen.getByRole("button", { name: "Export selected" }));
    await userEvent.click(screen.getByRole("button", { name: "Export all" }));

    await waitFor(() => {
      expect(saved).toHaveLength(2);
    });
    expect(saved[0].suggestedName).toBe("quiet.json");
    expect(JSON.parse(saved[0].contents)).toMatchObject({ name: "quiet" });
    expect(saved[1].suggestedName).toBe("fw-fanctrl-config.json");
    expect(JSON.parse(saved[1].contents)).toMatchObject({ defaultStrategy: "quiet" });
  });

  it("shows sidebar errors when a strategy operation is invalid", async () => {
    render(
      <CurveEditorPage telemetry={sampleTelemetry()} chargingStrategy="" onSetCharging={vi.fn()} />,
    );
    // "quiet" is the default strategy and selected initially.
    await userEvent.click(screen.getByRole("button", { name: "Delete" }));
    expect(await screen.findByRole("alert")).toHaveTextContent(/default strategy/);
  });
});
