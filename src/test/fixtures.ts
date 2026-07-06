import type { FanctrlConfig, FanctrlState, TelemetrySnapshot } from "../lib/types";

export function sampleConfig(): FanctrlConfig {
  return {
    $schema: "./config.schema.json",
    defaultStrategy: "quiet",
    strategyOnDischarging: "",
    strategies: {
      quiet: {
        fanSpeedUpdateFrequency: 3,
        movingAverageInterval: 30,
        speedCurve: [
          { temp: 0, speed: 0 },
          { temp: 60, speed: 20 },
          { temp: 85, speed: 100 },
        ],
      },
      medium: {
        fanSpeedUpdateFrequency: 5,
        movingAverageInterval: 30,
        speedCurve: [
          { temp: 0, speed: 15 },
          { temp: 75, speed: 80 },
          { temp: 85, speed: 100 },
        ],
      },
    },
  };
}

export function sampleState(overrides: Partial<FanctrlState> = {}): FanctrlState {
  return {
    strategy: "quiet",
    default: true,
    speed: 20,
    temperature: 55,
    movingAverageTemperature: 54,
    effectiveTemperature: 54,
    active: true,
    configuration: { path: "/etc/fw-fanctrl/config.json", data: sampleConfig() },
    ...overrides,
  };
}

export function sampleTelemetry(overrides: Partial<TelemetrySnapshot> = {}): TelemetrySnapshot {
  return {
    state: sampleState(),
    error: null,
    probe: "ready",
    fanRpms: [2400, 2500],
    power: "ac-idle",
    ...overrides,
  };
}
