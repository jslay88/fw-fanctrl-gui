import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { describe, expect, it } from "vitest";
import { DashboardPage } from "./DashboardPage";
import { emptyHistory, sampleHistory, sampleTelemetry } from "../test/fixtures";

describe("DashboardPage", () => {
  it("shows a waiting message without telemetry", () => {
    render(<DashboardPage telemetry={null} history={emptyHistory()} />);
    expect(screen.getByText(/waiting for the fw-fanctrl service/i)).toBeInTheDocument();
  });

  it("shows the backend error when the service is unreachable", () => {
    render(
      <DashboardPage
        telemetry={sampleTelemetry({ state: null, error: "socket gone", probe: "service-down" })}
        history={emptyHistory()}
      />,
    );
    expect(screen.getByText("socket gone")).toBeInTheDocument();
  });

  it("renders temperatures, speed, and RPM", () => {
    render(<DashboardPage telemetry={sampleTelemetry()} history={emptyHistory()} />);
    expect(screen.getByText("55.0°C")).toBeInTheDocument();
    expect(screen.getByText("54.0°C")).toBeInTheDocument();
    expect(screen.getByText("20%")).toBeInTheDocument();
    expect(screen.getByText("2400 / 2500")).toBeInTheDocument();
  });

  it("draws sparklines behind the metrics once history accumulates", () => {
    const { rerender } = render(
      <DashboardPage telemetry={sampleTelemetry()} history={emptyHistory()} />,
    );
    expect(screen.queryByTestId("sparkline-Temperature")).not.toBeInTheDocument();

    rerender(<DashboardPage telemetry={sampleTelemetry()} history={sampleHistory()} />);
    expect(screen.getByTestId("sparkline-Temperature")).toBeInTheDocument();
    expect(screen.getByTestId("sparkline-Fan RPM")).toBeInTheDocument();
  });

  it("switches strategy through the quick selector", async () => {
    const calls: unknown[] = [];
    mockIPC((cmd, args) => {
      if (cmd === "set_strategy") calls.push(args);
      return undefined;
    });

    render(<DashboardPage telemetry={sampleTelemetry()} history={emptyHistory()} />);
    await userEvent.selectOptions(screen.getByLabelText("Strategy"), "medium");

    await waitFor(() => {
      expect(calls).toEqual([{ name: "medium" }]);
    });
  });

  it("pauses when active and offers resume when paused", async () => {
    const commands: string[] = [];
    mockIPC((cmd) => {
      commands.push(cmd);
      return undefined;
    });

    const telemetry = sampleTelemetry();
    const { rerender } = render(<DashboardPage telemetry={telemetry} history={emptyHistory()} />);
    await userEvent.click(screen.getByRole("button", { name: /pause fan control/i }));
    await waitFor(() => {
      expect(commands).toContain("pause");
    });

    telemetry.state!.active = false;
    rerender(<DashboardPage telemetry={{ ...telemetry }} history={emptyHistory()} />);
    expect(screen.getByText(/fan control is paused/i)).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: /resume fan control/i }));
    await waitFor(() => {
      expect(commands).toContain("resume");
    });
  });

  it("offers reset when a non-default strategy is active", async () => {
    const commands: string[] = [];
    mockIPC((cmd) => {
      commands.push(cmd);
      return undefined;
    });

    const telemetry = sampleTelemetry();
    telemetry.state!.default = false;
    telemetry.state!.strategy = "medium";
    render(<DashboardPage telemetry={telemetry} history={emptyHistory()} />);

    await userEvent.click(screen.getByRole("button", { name: /reset to default/i }));
    await waitFor(() => {
      expect(commands).toContain("reset_strategy");
    });
  });

  it("surfaces IPC failures", async () => {
    mockIPC((cmd) => {
      if (cmd === "set_strategy") return Promise.reject(new Error("nope"));
      return undefined;
    });

    render(<DashboardPage telemetry={sampleTelemetry()} history={emptyHistory()} />);
    await userEvent.selectOptions(screen.getByLabelText("Strategy"), "medium");
    expect(await screen.findByRole("alert")).toHaveTextContent(/nope/);
  });
});
