import { beforeEach, describe, expect, it, vi } from "vitest";
import { DEFAULT_SETTINGS, loadSettings, saveSettings } from "./settings";

const store = vi.hoisted(() => ({
  values: new Map<string, unknown>(),
  failing: false,
}));

vi.mock("@tauri-apps/plugin-store", () => ({
  load: () => {
    if (store.failing) return Promise.reject(new Error("store unavailable"));
    return Promise.resolve({
      get: (key: string) => Promise.resolve(store.values.get(key)),
      set: (key: string, value: unknown) => {
        store.values.set(key, value);
        return Promise.resolve();
      },
    });
  },
}));

describe("settings persistence", () => {
  beforeEach(() => {
    store.values.clear();
    store.failing = false;
  });

  it("returns defaults when nothing is persisted", async () => {
    await expect(loadSettings()).resolves.toEqual(DEFAULT_SETTINGS);
  });

  it("round-trips saved settings", async () => {
    const custom = { ...DEFAULT_SETTINGS, theme: "dark" as const, pollIntervalMs: 5000 };
    await saveSettings(custom);
    await expect(loadSettings()).resolves.toEqual(custom);
  });

  it("merges partial persisted settings over defaults", async () => {
    store.values.set("settings", { theme: "light" });
    await expect(loadSettings()).resolves.toEqual({ ...DEFAULT_SETTINGS, theme: "light" });
  });

  it("falls back to defaults when the store is unavailable", async () => {
    store.failing = true;
    await expect(loadSettings()).resolves.toEqual(DEFAULT_SETTINGS);
    await expect(saveSettings(DEFAULT_SETTINGS)).resolves.toBeUndefined();
  });
});
