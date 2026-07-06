/**
 * Pure, immutable operations on the fw-fanctrl configuration used by the
 * strategy sidebar. All functions return a new config and throw descriptive
 * errors for invalid operations; callers surface these to the user.
 */

import type { CurvePoint, FanctrlConfig, Strategy } from "./types";

const DEFAULT_CURVE: CurvePoint[] = [
  { temp: 0, speed: 0 },
  { temp: 50, speed: 10 },
  { temp: 65, speed: 25 },
  { temp: 75, speed: 50 },
  { temp: 85, speed: 100 },
];

function cloneStrategy(strategy: Strategy): Strategy {
  return {
    ...strategy,
    speedCurve: strategy.speedCurve.map((point) => ({ ...point })),
  };
}

function assertExists(config: FanctrlConfig, name: string): void {
  if (!(name in config.strategies)) {
    throw new Error(`Strategy '${name}' does not exist`);
  }
}

function assertValidNewName(config: FanctrlConfig, name: string): void {
  if (name.trim() === "") {
    throw new Error("Strategy name must not be empty");
  }
  if (name in config.strategies) {
    throw new Error(`Strategy '${name}' already exists`);
  }
}

/** Generates a unique name from a base, appending a numeric suffix if needed. */
export function uniqueName(config: FanctrlConfig, base: string): string {
  if (!(base in config.strategies)) return base;
  for (let i = 2; ; i++) {
    const candidate = `${base}-${String(i)}`;
    if (!(candidate in config.strategies)) return candidate;
  }
}

/** Adds a new strategy with a sensible starter curve. */
export function addStrategy(config: FanctrlConfig, name: string): FanctrlConfig {
  assertValidNewName(config, name);
  const strategy: Strategy = {
    fanSpeedUpdateFrequency: 5,
    movingAverageInterval: 30,
    speedCurve: DEFAULT_CURVE.map((point) => ({ ...point })),
  };
  return {
    ...config,
    strategies: { ...config.strategies, [name]: strategy },
  };
}

/** Duplicates an existing strategy under a new name. */
export function duplicateStrategy(
  config: FanctrlConfig,
  source: string,
  newName: string,
): FanctrlConfig {
  assertExists(config, source);
  assertValidNewName(config, newName);
  return {
    ...config,
    strategies: {
      ...config.strategies,
      [newName]: cloneStrategy(config.strategies[source]),
    },
  };
}

/** Renames a strategy, updating default/discharging references. */
export function renameStrategy(
  config: FanctrlConfig,
  oldName: string,
  newName: string,
): FanctrlConfig {
  assertExists(config, oldName);
  if (oldName === newName) return config;
  assertValidNewName(config, newName);

  const strategies: Record<string, Strategy> = {};
  for (const [name, strategy] of Object.entries(config.strategies)) {
    strategies[name === oldName ? newName : name] = strategy;
  }

  return {
    ...config,
    defaultStrategy: config.defaultStrategy === oldName ? newName : config.defaultStrategy,
    strategyOnDischarging:
      config.strategyOnDischarging === oldName ? newName : config.strategyOnDischarging,
    strategies,
  };
}

/** Deletes a strategy; refuses when it is the default or discharging strategy. */
export function deleteStrategy(config: FanctrlConfig, name: string): FanctrlConfig {
  assertExists(config, name);
  if (config.defaultStrategy === name) {
    throw new Error(`Cannot delete '${name}': it is the default strategy`);
  }
  if (config.strategyOnDischarging === name) {
    throw new Error(`Cannot delete '${name}': it is the discharging strategy`);
  }
  if (Object.keys(config.strategies).length <= 1) {
    throw new Error("Cannot delete the last strategy");
  }

  const strategies = { ...config.strategies };
  // Dynamic delete is the point here: strategies is a plain string-keyed map.
  // eslint-disable-next-line @typescript-eslint/no-dynamic-delete
  delete strategies[name];
  return { ...config, strategies };
}

/** Replaces a strategy's contents. */
export function updateStrategy(
  config: FanctrlConfig,
  name: string,
  strategy: Strategy,
): FanctrlConfig {
  assertExists(config, name);
  return {
    ...config,
    strategies: { ...config.strategies, [name]: cloneStrategy(strategy) },
  };
}

/** Sets the default strategy. */
export function setDefaultStrategy(config: FanctrlConfig, name: string): FanctrlConfig {
  assertExists(config, name);
  return { ...config, defaultStrategy: name };
}

/** Sets the discharging strategy; empty string clears it. */
export function setDischargingStrategy(config: FanctrlConfig, name: string): FanctrlConfig {
  if (name !== "") assertExists(config, name);
  return { ...config, strategyOnDischarging: name };
}
