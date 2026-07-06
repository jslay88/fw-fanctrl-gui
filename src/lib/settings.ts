/** App settings persisted with tauri-plugin-store. */

import { load } from "@tauri-apps/plugin-store";

export type ThemePreference = "system" | "light" | "dark";

export interface AppSettings {
  theme: ThemePreference;
  startMinimized: boolean;
  pollIntervalMs: number;
  /** Strategy applied while the battery is charging ("" = disabled). */
  chargingStrategy: string;
  /**
   * Treat the battery as charged at `chargedThresholdPercent`. For batteries
   * with a charge limit the kernel reports "Charging" indefinitely; this lets
   * the charging strategy release once the limit is reached.
   */
  chargedThresholdEnabled: boolean;
  /** Charge percentage at which the battery counts as charged. */
  chargedThresholdPercent: number;
}

export const DEFAULT_SETTINGS: AppSettings = {
  theme: "system",
  startMinimized: false,
  pollIntervalMs: 2000,
  chargingStrategy: "",
  chargedThresholdEnabled: false,
  chargedThresholdPercent: 80,
};

/** Clamps the charged percentage to its valid range. */
export function clampChargedPercent(percent: number): number {
  return Math.min(99, Math.max(1, percent));
}

/** The charged threshold to push to the backend (`null` = disabled). */
export function chargedThreshold(settings: AppSettings): number | null {
  return settings.chargedThresholdEnabled
    ? clampChargedPercent(settings.chargedThresholdPercent)
    : null;
}

const STORE_FILE = "settings.json";
const KEY = "settings";

/** Loads persisted settings, falling back to defaults on any failure. */
export async function loadSettings(): Promise<AppSettings> {
  try {
    const store = await load(STORE_FILE, { autoSave: true, defaults: {} });
    const saved = await store.get<Partial<AppSettings>>(KEY);
    return { ...DEFAULT_SETTINGS, ...saved };
  } catch {
    return DEFAULT_SETTINGS;
  }
}

/** Persists settings; failures are silent (settings still apply in-session). */
export async function saveSettings(settings: AppSettings): Promise<void> {
  try {
    const store = await load(STORE_FILE, { autoSave: true, defaults: {} });
    await store.set(KEY, settings);
  } catch {
    // Store unavailable (tests / first run failure); ignore.
  }
}
