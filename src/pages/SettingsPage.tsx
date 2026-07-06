import { useEffect, useState } from "react";
import { disable, enable, isEnabled } from "@tauri-apps/plugin-autostart";
import { Select } from "../components/Select";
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
        <div className="flex items-center gap-3 text-sm">
          <span className="w-40">Theme</span>
          <Select
            ariaLabel="Theme"
            className="min-w-40"
            value={settings.theme}
            onChange={(value) => {
              onUpdate({ theme: value as ThemePreference });
            }}
            options={THEMES.map((theme) => ({ value: theme.value, label: theme.label }))}
          />
        </div>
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
          <div className="flex items-center gap-3">
            <span className="w-40">Default strategy</span>
            <Select
              ariaLabel="Default strategy"
              className="min-w-40"
              value={config?.defaultStrategy ?? ""}
              disabled={config === null}
              onChange={(name) => {
                if (config !== null) applyConfigChange(setDefaultStrategy(config, name));
              }}
              options={strategies.map((name) => ({ value: name, label: name }))}
            />
          </div>
          <div className="flex items-center gap-3">
            <span className="w-40">Strategy on battery</span>
            <Select
              ariaLabel="Strategy on battery"
              className="min-w-40"
              value={config?.strategyOnDischarging ?? ""}
              disabled={config === null}
              onChange={(name) => {
                if (config !== null) applyConfigChange(setDischargingStrategy(config, name));
              }}
              options={[
                { value: "", label: "Off (use default)" },
                ...strategies.map((name) => ({ value: name, label: name })),
              ]}
            />
          </div>
          <div className="flex items-center gap-3">
            <span className="w-40">Strategy while charging</span>
            <Select
              ariaLabel="Strategy while charging"
              className="min-w-40"
              value={settings.chargingStrategy}
              onChange={(name) => {
                onUpdate({ chargingStrategy: name });
              }}
              options={[
                { value: "", label: "Off (use default)" },
                ...strategies.map((name) => ({ value: name, label: name })),
              ]}
            />
          </div>
          <p className="text-xs text-zinc-500 dark:text-zinc-400">
            Default and on-battery are stored in the fw-fanctrl configuration and apply immediately.
            The charging strategy is handled by this app: it applies while the battery is charging
            and the default returns when charging finishes. All three can also be assigned from the
            Fan Curves tab.
          </p>
        </div>
      </Card>

      <Card title="Battery">
        <div className="flex flex-col gap-2 text-sm">
          <div className="flex items-center gap-3">
            <label className="flex items-center gap-3">
              <input
                type="checkbox"
                checked={settings.chargedThresholdEnabled}
                onChange={(e) => {
                  onUpdate({ chargedThresholdEnabled: e.target.checked });
                }}
              />
              <span>Treat battery as charged at</span>
            </label>
            <NumberField
              ariaLabel="Charged percentage"
              min={1}
              max={99}
              step={1}
              className="w-20"
              value={settings.chargedThresholdPercent}
              disabled={!settings.chargedThresholdEnabled}
              onCommit={(value) => {
                onUpdate({ chargedThresholdPercent: value });
              }}
            />
            <span>%</span>
          </div>
          <p className="text-xs text-zinc-500 dark:text-zinc-400">
            With a battery charge limit the system may report “charging” indefinitely without ever
            reaching full. Enable this so the charging strategy releases once the battery reaches
            the given percentage.
          </p>
        </div>
      </Card>

      <Card title="Telemetry">
        <label className="flex items-center gap-3 text-sm">
          <span className="w-40">Poll interval (ms)</span>
          <NumberField
            min={500}
            max={10000}
            step={100}
            className="w-28"
            value={settings.pollIntervalMs}
            onCommit={(value) => {
              onUpdate({ pollIntervalMs: value });
            }}
          />
        </label>
      </Card>
    </div>
  );
}

interface NumberFieldProps {
  value: number;
  min: number;
  max: number;
  step: number;
  onCommit: (value: number) => void;
  ariaLabel?: string;
  disabled?: boolean;
  className?: string;
}

/**
 * Number input that tracks the raw text while focused. A controlled numeric
 * input would coerce an emptied field to 0 mid-edit (showing values like
 * "090"); here valid values are committed (clamped to min/max) as they are
 * typed and the display falls back to the committed value on blur.
 */
function NumberField({
  value,
  min,
  max,
  step,
  onCommit,
  ariaLabel,
  disabled = false,
  className = "",
}: NumberFieldProps) {
  const [draft, setDraft] = useState<string | null>(null);

  return (
    <input
      type="number"
      aria-label={ariaLabel}
      min={min}
      max={max}
      step={step}
      className={className}
      disabled={disabled}
      value={draft ?? value}
      onChange={(e) => {
        const raw = e.target.value;
        setDraft(raw);
        const parsed = Number(raw);
        if (raw !== "" && !Number.isNaN(parsed)) {
          onCommit(Math.min(max, Math.max(min, parsed)));
        }
      }}
      onBlur={() => {
        setDraft(null);
      }}
    />
  );
}
