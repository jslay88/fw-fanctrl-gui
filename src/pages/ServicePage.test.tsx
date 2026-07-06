import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { describe, expect, it } from "vitest";
import { ServicePage } from "./ServicePage";
import type { ServiceStatus, UnitAction } from "../lib/types";

function mockService(initial: ServiceStatus) {
  const status = { ...initial };
  const actions: UnitAction[] = [];
  mockIPC((cmd, args) => {
    if (cmd === "service_status") return { ...status };
    if (cmd === "service_action") {
      const action = (args as { action: UnitAction }).action;
      actions.push(action);
      if (action === "start") status.activeState = "active";
      if (action === "stop") status.activeState = "inactive";
      if (action === "enable") status.enabledState = "enabled";
      if (action === "disable") status.enabledState = "disabled";
      return undefined;
    }
    return undefined;
  });
  return actions;
}

describe("ServicePage", () => {
  it("renders the unit status", async () => {
    mockService({ activeState: "active", enabledState: "enabled" });
    render(<ServicePage probe="ready" />);
    expect(await screen.findByText("active")).toBeInTheDocument();
    expect(screen.getByText("enabled")).toBeInTheDocument();
  });

  it("stops an active service and refreshes the status", async () => {
    const actions = mockService({ activeState: "active", enabledState: "enabled" });
    render(<ServicePage probe="ready" />);

    await userEvent.click(await screen.findByRole("button", { name: "Stop service" }));

    await waitFor(() => {
      expect(actions).toEqual(["stop"]);
    });
    expect(await screen.findByText("inactive")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Start service" })).toBeInTheDocument();
  });

  it("warns that the app cannot work while the service is stopped", async () => {
    mockService({ activeState: "inactive", enabledState: "disabled" });
    render(<ServicePage probe="service-down" />);
    expect(await screen.findByText(/service is not running/i)).toBeInTheDocument();
  });

  it("shows no stopped-service warning while the service is active", async () => {
    mockService({ activeState: "active", enabledState: "enabled" });
    render(<ServicePage probe="ready" />);
    await screen.findByText("active");
    expect(screen.queryByText(/service is not running/i)).not.toBeInTheDocument();
  });

  it("starts an inactive service", async () => {
    const actions = mockService({ activeState: "inactive", enabledState: "disabled" });
    render(<ServicePage probe="ready" />);

    await userEvent.click(await screen.findByRole("button", { name: "Start service" }));
    await waitFor(() => {
      expect(actions).toEqual(["start"]);
    });
  });

  it("toggles enablement", async () => {
    const actions = mockService({ activeState: "active", enabledState: "disabled" });
    render(<ServicePage probe="ready" />);

    await userEvent.click(await screen.findByRole("button", { name: /enable at boot/i }));
    await waitFor(() => {
      expect(actions).toEqual(["enable"]);
    });
    expect(await screen.findByRole("button", { name: /disable at boot/i })).toBeInTheDocument();
  });

  it("shows action failures", async () => {
    mockIPC((cmd) => {
      if (cmd === "service_status") {
        return { activeState: "active", enabledState: "enabled" };
      }
      if (cmd === "service_action") {
        return Promise.reject(new Error("Interactive authentication required"));
      }
      return undefined;
    });

    render(<ServicePage probe="ready" />);
    await userEvent.click(await screen.findByRole("button", { name: /restart service/i }));
    expect(await screen.findByRole("alert")).toHaveTextContent(/authentication required/i);
  });

  it("guides installation when fw-fanctrl is missing", () => {
    mockService({ activeState: "unknown", enabledState: "unknown" });
    render(<ServicePage probe="not-installed" />);
    expect(screen.getByText(/is not installed/i)).toBeInTheDocument();
    expect(screen.getByRole("link")).toHaveAttribute(
      "href",
      "https://github.com/TamtamHero/fw-fanctrl",
    );
  });

  it("warns about unsupported versions", () => {
    mockService({ activeState: "active", enabledState: "enabled" });
    render(<ServicePage probe="unsupported" />);
    expect(screen.getByText(/does not support the JSON API/i)).toBeInTheDocument();
  });
});
