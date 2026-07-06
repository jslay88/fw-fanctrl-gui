/**
 * Types mirroring the Rust models in `src-tauri/src/models.rs`.
 * Update both files together.
 */

/** A single point on a fan curve: fan speed (%) at a temperature (deg C). */
export interface CurvePoint {
  temp: number;
  speed: number;
}

/** A named fan strategy from the fw-fanctrl configuration. */
export interface Strategy {
  fanSpeedUpdateFrequency?: number;
  movingAverageInterval?: number;
  speedCurve: CurvePoint[];
}

/** The full fw-fanctrl configuration; strategy key order is meaningful. */
export interface FanctrlConfig {
  $schema?: string;
  defaultStrategy: string;
  strategyOnDischarging: string;
  strategies: Record<string, Strategy>;
}

/** Configuration info as reported by `fw-fanctrl print all`. */
export interface ConfigurationInfo {
  path: string;
  data: FanctrlConfig;
}

/** Live service state. */
export interface FanctrlState {
  strategy: string;
  default: boolean;
  speed: number;
  temperature: number;
  movingAverageTemperature: number;
  effectiveTemperature: number;
  active: boolean;
  configuration: ConfigurationInfo;
}

/** systemd unit status for the fw-fanctrl service. */
export interface ServiceStatus {
  activeState: string;
  enabledState: string;
}

/** Result of probing the fw-fanctrl installation. */
export type ProbeStatus = "ready" | "service-down" | "unsupported" | "not-installed";

/** A saved configuration backup. */
export interface BackupEntry {
  name: string;
  createdAt: number;
}

/** Simplified battery power state. */
export type PowerState = "charging" | "discharging" | "ac-idle" | "unknown";

/** Snapshot pushed by the backend telemetry poller. */
export interface TelemetrySnapshot {
  state: FanctrlState | null;
  error: string | null;
  probe: ProbeStatus;
  fanRpms: number[];
  power: PowerState;
}

/** A privileged operation on the fw-fanctrl systemd unit. */
export type UnitAction = "start" | "stop" | "restart" | "enable" | "disable";
