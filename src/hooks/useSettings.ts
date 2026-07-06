import { useEffect, useState } from "react";
import { api } from "../lib/ipc";
import {
  chargedThreshold,
  DEFAULT_SETTINGS,
  loadSettings,
  saveSettings,
  type AppSettings,
} from "../lib/settings";

/**
 * Persisted app settings. Updates are saved to the store and side effects
 * (backend poll interval) are pushed immediately.
 */
export function useSettings() {
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [loaded, setLoaded] = useState(false);

  useEffect(() => {
    let cancelled = false;
    void loadSettings().then((persisted) => {
      if (cancelled) return;
      setSettings(persisted);
      setLoaded(true);
      void api.setPollInterval(persisted.pollIntervalMs).catch(() => undefined);
      void api.setChargingStrategy(persisted.chargingStrategy || null).catch(() => undefined);
      void api.setChargedThreshold(chargedThreshold(persisted)).catch(() => undefined);
    });
    return () => {
      cancelled = true;
    };
  }, []);

  const update = (partial: Partial<AppSettings>) => {
    setSettings((current) => {
      const next = { ...current, ...partial };
      void saveSettings(next);
      if (partial.pollIntervalMs !== undefined) {
        void api.setPollInterval(next.pollIntervalMs).catch(() => undefined);
      }
      if (partial.chargingStrategy !== undefined) {
        void api.setChargingStrategy(next.chargingStrategy || null).catch(() => undefined);
      }
      if (
        partial.chargedThresholdEnabled !== undefined ||
        partial.chargedThresholdPercent !== undefined
      ) {
        void api.setChargedThreshold(chargedThreshold(next)).catch(() => undefined);
      }
      return next;
    });
  };

  return { settings, update, loaded };
}
