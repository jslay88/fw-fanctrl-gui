import { useEffect, useState } from "react";
import { disable, enable, isEnabled } from "@tauri-apps/plugin-autostart";
import { Banner, Card } from "../components/ui";
import { setDefaultStrategy, setDischargingStrategy } from "../lib/config";
import { api } from "../lib/ipc";
import type { AppSettings, ThemePreference } from "../lib/settings";
import type { FanctrlConfig } from "../lib/types";

interface SettingsPageProps {
  settings: AppSettings;
  onUpdate: (partial: Partial<AppSettings>) => void;
  /** Live service config, for the strategy role pickers. */
  config?: FanctrlConfig | null;
}

const THEMES: { value: ThemePreference; label: string }[] = [
  { value: "system", label: "Follow system" },
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
];

/** App preferences: theme, autostart, strategy roles, and poll interval. */
export function SettingsPage({ settings, onUpdate, config = null }: SettingsPageProps) {
  const [autostart, setAutostart] = useState<boolean | null>(null);
  const [error, setError] = useState<string | null>(null);

  const strategies = Object.keys(config?.strategies ?? {});

  const applyConfigChange = (next: FanctrlConfig) => {
    setError(null);
    api.applyConfig(next).catch((e: unknown) => {
      setError(typeof e === "string" ? e : String(e));
    });
  };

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

      <Card title="Strategy roles">
        <div className="flex flex-col gap-2 text-sm">
          <label className="flex items-center gap-3">
            <span className="w-40">Default strategy</span>
            <select
              aria-label="Default strategy"
              className="min-w-40"
              value={config?.defaultStrategy ?? ""}
              disabled={config === null}
              onChange={(e) => {
                if (config !== null) applyConfigChange(setDefaultStrategy(config, e.target.value));
              }}
            >
              {strategies.map((name) => (
                <option key={name} value={name}>
                  {name}
                </option>
              ))}
            </select>
          </label>
          <label className="flex items-center gap-3">
            <span className="w-40">Strategy on battery</span>
            <select
              aria-label="Strategy on battery"
              className="min-w-40"
              value={config?.strategyOnDischarging ?? ""}
              disabled={config === null}
              onChange={(e) => {
                if (config !== null) {
                  applyConfigChange(setDischargingStrategy(config, e.target.value));
                }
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
            Default and on-battery are stored in the fw-fanctrl configuration and apply immediately.
            The charging strategy is handled by this app: it applies while the battery is charging
            and the default returns when charging finishes. All three can also be assigned from the
            Fan Curves tab.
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
