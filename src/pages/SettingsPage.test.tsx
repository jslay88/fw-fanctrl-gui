import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { SettingsPage } from "./SettingsPage";
import { DEFAULT_SETTINGS, type AppSettings } from "../lib/settings";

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
    await userEvent.selectOptions(screen.getByLabelText("Theme"), "dark");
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

  it("selects and clears the charging strategy", async () => {
    const onUpdate = vi.fn();
    render(
      <SettingsPage
        settings={DEFAULT_SETTINGS}
        onUpdate={onUpdate}
        strategies={["quiet", "performance"]}
      />,
    );

    const picker = screen.getByLabelText("Strategy while charging");
    await userEvent.selectOptions(picker, "performance");
    expect(onUpdate).toHaveBeenCalledWith({ chargingStrategy: "performance" });

    await userEvent.selectOptions(picker, "");
    expect(onUpdate).toHaveBeenCalledWith({ chargingStrategy: "" });
  });

  it("offers only the off option when no strategies are known", () => {
    render(<SettingsPage settings={DEFAULT_SETTINGS} onUpdate={vi.fn()} />);
    const picker = screen.getByLabelText("Strategy while charging");
    expect(picker.querySelectorAll("option")).toHaveLength(1);
  });
});
