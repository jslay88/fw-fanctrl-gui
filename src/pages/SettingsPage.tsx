import { useEffect, useState } from "react";
import { disable, enable, isEnabled } from "@tauri-apps/plugin-autostart";
import { Banner, Card } from "../components/ui";
import type { AppSettings, ThemePreference } from "../lib/settings";

interface SettingsPageProps {
  settings: AppSettings;
  onUpdate: (partial: Partial<AppSettings>) => void;
  /** Strategy names from the live config, for the charging strategy picker. */
  strategies?: string[];
}

const THEMES: { value: ThemePreference; label: string }[] = [
  { value: "system", label: "Follow system" },
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
];

/** App preferences: theme, autostart, charging strategy, and poll interval. */
export function SettingsPage({ settings, onUpdate, strategies = [] }: SettingsPageProps) {
  const [autostart, setAutostart] = useState<boolean | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    isEnabled()
      .then(setAutostart)
      .catch(() => {
        setAutostart(null);
      });
  }, []);

  const toggleAutostart = (next: boolean) => {
    setAutostart(next);
    (next ? enable() : disable()).catch((e: unknown) => {
      setAutostart(!next);
      setError(typeof e === "string" ? e : String(e));
    });
  };

  return (
    <div className="flex max-w-xl flex-col gap-3">
      {error !== null && <Banner tone="error">{error}</Banner>}

      <Card title="Appearance">
        <label className="flex items-center gap-3 text-sm">
          <span className="w-40">Theme</span>
          <select
            aria-label="Theme"
            className="min-w-40"
            value={settings.theme}
            onChange={(e) => {
              onUpdate({ theme: e.target.value as ThemePreference });
            }}
          >
            {THEMES.map((theme) => (
              <option key={theme.value} value={theme.value}>
                {theme.label}
              </option>
            ))}
          </select>
        </label>
      </Card>

      <Card title="Startup">
        <div className="flex flex-col gap-2 text-sm">
          <label className="flex items-center gap-3">
            <input
              type="checkbox"
              checked={autostart ?? false}
              disabled={autostart === null}
              onChange={(e) => {
                toggleAutostart(e.target.checked);
              }}
            />
            <span>Launch at login</span>
          </label>
          <label className="flex items-center gap-3">
            <input
              type="checkbox"
              checked={settings.startMinimized}
              onChange={(e) => {
                onUpdate({ startMinimized: e.target.checked });
              }}
            />
            <span>Start minimized to tray</span>
          </label>
        </div>
      </Card>

      <Card title="Power">
        <div className="flex flex-col gap-2 text-sm">
          <label className="flex items-center gap-3">
            <span className="w-40">Strategy while charging</span>
            <select
              aria-label="Strategy while charging"
              className="min-w-40"
              value={settings.chargingStrategy}
              onChange={(e) => {
                onUpdate({ chargingStrategy: e.target.value });
              }}
            >
              <option value="">Off (use default)</option>
              {strategies.map((name) => (
                <option key={name} value={name}>
                  {name}
                </option>
              ))}
            </select>
          </label>
          <p className="text-xs text-zinc-500 dark:text-zinc-400">
            Charging generates extra heat. Pick a more aggressive strategy to apply automatically
            while the battery is charging; the default strategy returns when charging finishes.
            fw-fanctrl still handles the on-battery strategy itself.
          </p>
        </div>
      </Card>

      <Card title="Telemetry">
        <label className="flex items-center gap-3 text-sm">
          <span className="w-40">Poll interval (ms)</span>
          <input
            type="number"
            min="500"
            max="10000"
            step="100"
            className="w-28"
            value={settings.pollIntervalMs}
            onChange={(e) => {
              const value = Number(e.target.value);
              if (!Number.isNaN(value)) onUpdate({ pollIntervalMs: value });
            }}
          />
        </label>
      </Card>
    </div>
  );
}
