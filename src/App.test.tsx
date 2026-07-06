import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";
import { sampleTelemetry } from "./test/fixtures";

vi.mock("@tauri-apps/plugin-autostart", () => ({
  isEnabled: () => Promise.resolve(false),
  enable: () => Promise.resolve(),
  disable: () => Promise.resolve(),
}));

vi.mock("@tauri-apps/plugin-store", () => ({
  load: () => Promise.reject(new Error("no store in tests")),
}));

describe("App", () => {
  beforeEach(() => {
    mockIPC((cmd) => {
      if (cmd === "get_telemetry") return sampleTelemetry();
      if (cmd === "service_status") {
        return { activeState: "active", enabledState: "enabled" };
      }
      return undefined;
    });
  });

  it("renders the dashboard by default", async () => {
    render(<App />);
    expect(await screen.findByText("55.0°C")).toBeInTheDocument();
  });

  it("navigates between pages", async () => {
    render(<App />);
    await screen.findByText("55.0°C");

    await userEvent.click(screen.getByRole("button", { name: "Fan Curves" }));
    expect(screen.getByRole("img", { name: /fan curve editor/i })).toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: "Service" }));
    expect(await screen.findByText(/service control/i)).toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: "Settings" }));
    expect(screen.getByLabelText("Theme")).toBeInTheDocument();
  });

  it("shows a probe banner when fw-fanctrl is unavailable", async () => {
    mockIPC((cmd) => {
      if (cmd === "get_telemetry") {
        return sampleTelemetry({ state: null, error: "down", probe: "service-down" });
      }
      return undefined;
    });

    render(<App />);
    expect(await screen.findByText(/fw-fanctrl is unavailable/i)).toBeInTheDocument();
  });
});
