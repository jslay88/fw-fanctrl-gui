/**
 * Import/export of fan curves. Single strategies use a small wrapper format;
 * "export all" writes a plain fw-fanctrl config, so exports are drop-in
 * compatible with /etc/fw-fanctrl/config.json. Import detects either shape.
 */

import { uniqueName } from "./config";
import { isValidCurve } from "./curve";
import type { CurvePoint, FanctrlConfig, Strategy } from "./types";

/** Marker distinguishing single-strategy exports from full configs. */
const STRATEGY_MARKER = "fw-fanctrl-gui/strategy";

export type ImportPayload =
  | { kind: "strategy"; name: string; strategy: Strategy }
  | { kind: "config"; config: FanctrlConfig };

/** Serializes one named strategy for export. */
export function exportStrategy(name: string, strategy: Strategy): string {
  return JSON.stringify({ format: STRATEGY_MARKER, name, strategy }, null, 2);
}

/** Serializes the full config for export (fw-fanctrl config.json shape). */
export function exportConfig(config: FanctrlConfig): string {
  return JSON.stringify(config, null, 2);
}

/**
 * Parses an imported JSON document, accepting either a single-strategy export
 * or a full fw-fanctrl config. Throws descriptive errors for anything else.
 */
export function parseImport(text: string): ImportPayload {
  let data: unknown;
  try {
    data = JSON.parse(text);
  } catch {
    throw new Error("The file is not valid JSON.");
  }
  if (typeof data !== "object" || data === null) {
    throw new Error("The file does not contain a JSON object.");
  }

  const record = data as Record<string, unknown>;
  if (record.format === STRATEGY_MARKER) {
    if (typeof record.name !== "string" || record.name.trim() === "") {
      throw new Error("The strategy export is missing a name.");
    }
    return {
      kind: "strategy",
      name: record.name,
      strategy: asStrategy(record.strategy, `strategy '${record.name}'`),
    };
  }
  if ("strategies" in record && "defaultStrategy" in record) {
    return { kind: "config", config: asConfig(record) };
  }
  throw new Error(
    "Unrecognized file: expected a strategy exported by this app or a fw-fanctrl config.json.",
  );
}

/**
 * Adds an imported strategy to the config under a collision-free name.
 * Returns the new config and the name actually used.
 */
export function importStrategy(
  config: FanctrlConfig,
  name: string,
  strategy: Strategy,
): { config: FanctrlConfig; name: string } {
  const finalName = uniqueName(config, name);
  return {
    config: {
      ...config,
      strategies: { ...config.strategies, [finalName]: strategy },
    },
    name: finalName,
  };
}

function asStrategy(data: unknown, context: string): Strategy {
  if (typeof data !== "object" || data === null) {
    throw new Error(`Missing strategy data for ${context}.`);
  }
  const record = data as Record<string, unknown>;
  const curve = asCurve(record.speedCurve, context);
  const strategy: Strategy = { speedCurve: curve };
  if (record.fanSpeedUpdateFrequency !== undefined) {
    strategy.fanSpeedUpdateFrequency = asOptionalNumber(
      record.fanSpeedUpdateFrequency,
      `${context} fanSpeedUpdateFrequency`,
    );
  }
  if (record.movingAverageInterval !== undefined) {
    strategy.movingAverageInterval = asOptionalNumber(
      record.movingAverageInterval,
      `${context} movingAverageInterval`,
    );
  }
  return strategy;
}

function asCurve(data: unknown, context: string): CurvePoint[] {
  if (!Array.isArray(data)) {
    throw new Error(`${context} has no speed curve.`);
  }
  const curve = data.map((point, i) => {
    const record = (typeof point === "object" && point !== null ? point : {}) as Record<
      string,
      unknown
    >;
    if (typeof record.temp !== "number" || typeof record.speed !== "number") {
      throw new Error(`${context} curve point ${String(i + 1)} is missing temp or speed.`);
    }
    return { temp: record.temp, speed: record.speed };
  });
  if (!isValidCurve(curve)) {
    throw new Error(
      `${context} curve is invalid: temperatures must be strictly ascending and values within 0-100.`,
    );
  }
  return curve;
}

function asConfig(record: Record<string, unknown>): FanctrlConfig {
  if (typeof record.defaultStrategy !== "string") {
    throw new Error("The config is missing a defaultStrategy.");
  }
  if (typeof record.strategies !== "object" || record.strategies === null) {
    throw new Error("The config has no strategies.");
  }

  const strategies: Record<string, Strategy> = {};
  for (const [name, strategy] of Object.entries(record.strategies)) {
    strategies[name] = asStrategy(strategy, `strategy '${name}'`);
  }
  if (Object.keys(strategies).length === 0) {
    throw new Error("The config has no strategies.");
  }
  if (!(record.defaultStrategy in strategies)) {
    throw new Error(`Default strategy '${record.defaultStrategy}' is not in the config.`);
  }

  const discharging =
    typeof record.strategyOnDischarging === "string" ? record.strategyOnDischarging : "";
  if (discharging !== "" && !(discharging in strategies)) {
    throw new Error(`Discharging strategy '${discharging}' is not in the config.`);
  }

  const config: FanctrlConfig = {
    defaultStrategy: record.defaultStrategy,
    strategyOnDischarging: discharging,
    strategies,
  };
  if (typeof record.$schema === "string") {
    config.$schema = record.$schema;
  }
  return config;
}

function asOptionalNumber(value: unknown, context: string): number {
  if (typeof value !== "number" || !Number.isFinite(value) || value <= 0) {
    throw new Error(`${context} must be a positive number.`);
  }
  return value;
}
