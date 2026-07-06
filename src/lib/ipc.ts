/**
 * Single wrapper around Tauri IPC. All backend calls go through this module so
 * components never import `invoke` directly.
 */

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  BackupEntry,
  FanctrlConfig,
  FanctrlState,
  ProbeStatus,
  ServiceStatus,
  TelemetrySnapshot,
  UnitAction,
} from "./types";

export const TELEMETRY_EVENT = "telemetry";

/** Invokes a backend command that returns no payload. */
const call = async (cmd: string, args?: Record<string, unknown>): Promise<void> => {
  await invoke(cmd, args);
};

export const api = {
  getState: () => invoke<FanctrlState>("get_state"),
  getTelemetry: () => invoke<TelemetrySnapshot>("get_telemetry"),
  probe: () => invoke<ProbeStatus>("probe"),
  setStrategy: (name: string) => call("set_strategy", { name }),
  resetStrategy: () => call("reset_strategy"),
  pause: () => call("pause"),
  resume: () => call("resume"),
  applyConfig: (config: FanctrlConfig) => call("apply_config", { config }),
  listBackups: () => invoke<BackupEntry[]>("list_backups"),
  restoreBackup: (name: string) => call("restore_backup", { name }),
  getFanRpms: () => invoke<number[]>("get_fan_rpms"),
  serviceStatus: () => invoke<ServiceStatus>("service_status"),
  serviceAction: (action: UnitAction) => call("service_action", { action }),
  setPollInterval: (ms: number) => call("set_poll_interval", { ms }),
  setChargingStrategy: (name: string | null) => call("set_charging_strategy", { name }),
  setChargedThreshold: (percent: number | null) => call("set_charged_threshold", { percent }),
  /** Native save dialog; resolves false when the user cancels. */
  saveJsonFile: (suggestedName: string, contents: string) =>
    invoke<boolean>("save_json_file", { suggestedName, contents }),
  /** Native open dialog; resolves null when the user cancels. */
  openJsonFile: () => invoke<string | null>("open_json_file"),
};

/** Subscribes to telemetry snapshots pushed by the backend poller. */
export function onTelemetry(callback: (snapshot: TelemetrySnapshot) => void): Promise<UnlistenFn> {
  return listen<TelemetrySnapshot>(TELEMETRY_EVENT, (event) => {
    callback(event.payload);
  });
}
