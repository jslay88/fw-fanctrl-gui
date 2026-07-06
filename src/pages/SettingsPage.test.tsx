import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { useState } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { SettingsPage } from "./SettingsPage";
import { DEFAULT_SETTINGS, type AppSettings } from "../lib/settings";
import type { FanctrlConfig } from "../lib/types";
import { sampleConfig } from "../test/fixtures";
import { chooseOption } from "../test/select";

/** Stateful wrapper so controlled inputs behave like in the real app. */
function StatefulSettings({ onUpdate }: { onUpdate: (partial: Partial<AppSettings>) => void }) {
  const [settings, setSettings] = useState(DEFAULT_SETTINGS);
  return (
    <SettingsPage
      settings={settings}
      onUpdate={(partial) => {
        onUpdate(partial);
        setSettings((current) => ({ ...current, ...partial }));
      }}
    />
  );
}

const autostart = vi.hoisted(() => ({
  isEnabled: vi.fn(),
  enable: vi.fn(),
  disable: vi.fn(),
}));

vi.mock("@tauri-apps/plugin-autostart", () => autostart);

describe("SettingsPage", () => {
  beforeEach(() => {
    autostart.isEnabled.mockResolvedValue(false);
    autostart.enable.mockResolvedValue(undefined);
    autostart.disable.mockResolvedValue(undefined);
  });

  it("changes the theme preference", async () => {
    const onUpdate = vi.fn();
    render(<SettingsPage settings={DEFAULT_SETTINGS} onUpdate={onUpdate} />);
    await chooseOption("Theme", "Dark");
    expect(onUpdate).toHaveBeenCalledWith({ theme: "dark" });
  });

  it("enables autostart via the plugin", async () => {
    const onUpdate = vi.fn();
    render(<SettingsPage settings={DEFAULT_SETTINGS} onUpdate={onUpdate} />);

    const checkbox = await screen.findByRole("checkbox", { name: /launch at login/i });
    await waitFor(() => {
      expect(checkbox).toBeEnabled();
    });
    await userEvent.click(checkbox);
    expect(autostart.enable).toHaveBeenCalled();
  });

  it("reflects an already-enabled autostart and disables it", async () => {
    autostart.isEnabled.mockResolvedValue(true);
    render(<SettingsPage settings={DEFAULT_SETTINGS} onUpdate={vi.fn()} />);

    const checkbox = await screen.findByRole("checkbox", { name: /launch at login/i });
    await waitFor(() => {
      expect(checkbox).toBeChecked();
    });
    await userEvent.click(checkbox);
    expect(autostart.disable).toHaveBeenCalled();
  });

  it("rolls back the toggle when the plugin call fails", async () => {
    autostart.enable.mockRejectedValue(new Error("no autostart dir"));
    render(<SettingsPage settings={DEFAULT_SETTINGS} onUpdate={vi.fn()} />);

    const checkbox = await screen.findByRole("checkbox", { name: /launch at login/i });
    await waitFor(() => {
      expect(checkbox).toBeEnabled();
    });
    await userEvent.click(checkbox);

    expect(await screen.findByRole("alert")).toHaveTextContent(/no autostart dir/);
    await waitFor(() => {
      expect(checkbox).not.toBeChecked();
    });
  });

  it("updates start minimized and poll interval", async () => {
    const onUpdate = vi.fn();
    render(<StatefulSettings onUpdate={onUpdate} />);

    await userEvent.click(screen.getByRole("checkbox", { name: /start minimized/i }));
    expect(onUpdate).toHaveBeenCalledWith({ startMinimized: true });

    const interval = screen.getByLabelText(/poll interval/i);
    await userEvent.clear(interval);
    await userEvent.type(interval, "3000");
    expect(onUpdate).toHaveBeenLastCalledWith({ pollIntervalMs: 3000 });
    expect(interval).toHaveValue(3000);
  });

  it("enables the charged percentage threshold and edits it", async () => {
    const onUpdate = vi.fn();
    render(<StatefulSettings onUpdate={onUpdate} />);

    const percent = screen.getByLabelText("Charged percentage");
    expect(percent).toBeDisabled();

    await userEvent.click(screen.getByRole("checkbox", { name: /treat battery as charged/i }));
    expect(onUpdate).toHaveBeenCalledWith({ chargedThresholdEnabled: true });
    expect(percent).toBeEnabled();

    await userEvent.clear(percent);
    await userEvent.type(percent, "85");
    expect(onUpdate).toHaveBeenLastCalledWith({ chargedThresholdPercent: 85 });
    expect(percent).toHaveValue(85);
  });

  it("shows exactly the typed digits without a forced leading zero", async () => {
    render(<StatefulSettings onUpdate={vi.fn()} />);
    await userEvent.click(screen.getByRole("checkbox", { name: /treat battery as charged/i }));

    const percent = screen.getByLabelText<HTMLInputElement>("Charged percentage");
    await userEvent.clear(percent);
    await userEvent.type(percent, "90");
    expect(percent.value).toBe("90");
  });

  it("clamps the charged percentage to 1-99 when leaving the field", async () => {
    const onUpdate = vi.fn();
    render(<StatefulSettings onUpdate={onUpdate} />);
    await userEvent.click(screen.getByRole("checkbox", { name: /treat battery as charged/i }));

    const percent = screen.getByLabelText("Charged percentage");
    await userEvent.clear(percent);
    await userEvent.type(percent, "150");
    await userEvent.tab();
    expect(onUpdate).toHaveBeenLastCalledWith({ chargedThresholdPercent: 99 });
    expect(percent).toHaveValue(99);

    await userEvent.clear(percent);
    await userEvent.type(percent, "0");
    await userEvent.tab();
    expect(onUpdate).toHaveBeenLastCalledWith({ chargedThresholdPercent: 1 });
    expect(percent).toHaveValue(1);
  });

  it("selects and clears the charging strategy", async () => {
    const onUpdate = vi.fn();
    render(
      <SettingsPage settings={DEFAULT_SETTINGS} onUpdate={onUpdate} config={sampleConfig()} />,
    );

    await chooseOption("Strategy while charging", "medium");
    expect(onUpdate).toHaveBeenCalledWith({ chargingStrategy: "medium" });

    await chooseOption("Strategy while charging", "Off (use default)");
    expect(onUpdate).toHaveBeenCalledWith({ chargingStrategy: "" });
  });

  it("applies default and battery strategy changes to the service config", async () => {
    const applied: unknown[] = [];
    mockIPC((cmd, args) => {
      if (cmd === "apply_config") applied.push(args);
      return undefined;
    });

    render(<SettingsPage settings={DEFAULT_SETTINGS} onUpdate={vi.fn()} config={sampleConfig()} />);

    await chooseOption("Default strategy", "medium");
    await waitFor(() => {
      expect(applied).toHaveLength(1);
    });
    expect((applied[0] as { config: FanctrlConfig }).config.defaultStrategy).toBe("medium");

    await chooseOption("Strategy on battery", "medium");
    await waitFor(() => {
      expect(applied).toHaveLength(2);
    });
    expect((applied[1] as { config: FanctrlConfig }).config.strategyOnDischarging).toBe("medium");
  });

  it("surfaces config apply failures", async () => {
    mockIPC((cmd) => {
      if (cmd === "apply_config") return Promise.reject(new Error("socket gone"));
      return undefined;
    });

    render(<SettingsPage settings={DEFAULT_SETTINGS} onUpdate={vi.fn()} config={sampleConfig()} />);
    await chooseOption("Default strategy", "medium");
    expect(await screen.findByRole("alert")).toHaveTextContent(/socket gone/);
  });

  it("disables the config-backed pickers when no config is known", async () => {
    render(<SettingsPage settings={DEFAULT_SETTINGS} onUpdate={vi.fn()} />);
    expect(screen.getByRole("button", { name: "Default strategy" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Strategy on battery" })).toBeDisabled();

    await userEvent.click(screen.getByRole("button", { name: "Strategy while charging" }));
    expect(screen.getAllByRole("option")).toHaveLength(1);
  });
});
