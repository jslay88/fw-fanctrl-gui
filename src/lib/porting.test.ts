import { describe, expect, it } from "vitest";
import { exportConfig, exportStrategy, importStrategy, parseImport } from "./porting";
import { sampleConfig } from "../test/fixtures";
import type { Strategy } from "./types";

const strategy: Strategy = {
  fanSpeedUpdateFrequency: 5,
  movingAverageInterval: 30,
  speedCurve: [
    { temp: 0, speed: 0 },
    { temp: 85, speed: 100 },
  ],
};

describe("export round-trips", () => {
  it("round-trips a single strategy", () => {
    const text = exportStrategy("cool", strategy);
    const payload = parseImport(text);
    expect(payload).toEqual({ kind: "strategy", name: "cool", strategy });
  });

  it("round-trips a full config", () => {
    const config = sampleConfig();
    const payload = parseImport(exportConfig(config));
    expect(payload).toEqual({ kind: "config", config });
  });

  it("accepts a raw fw-fanctrl config.json", () => {
    const raw = JSON.stringify({
      defaultStrategy: "lazy",
      strategyOnDischarging: "",
      strategies: { lazy: { speedCurve: [{ temp: 0, speed: 0 }] } },
    });
    const payload = parseImport(raw);
    expect(payload.kind).toBe("config");
  });
});

describe("parseImport validation", () => {
  it("rejects non-JSON", () => {
    expect(() => parseImport("not json")).toThrow(/not valid JSON/);
  });

  it("rejects unknown shapes", () => {
    expect(() => parseImport('{"foo": 1}')).toThrow(/Unrecognized file/);
  });

  it("rejects a strategy export without a name", () => {
    const text = JSON.stringify({ format: "fw-fanctrl-gui/strategy", strategy });
    expect(() => parseImport(text)).toThrow(/missing a name/);
  });

  it("rejects invalid curves", () => {
    const bad = JSON.stringify({
      format: "fw-fanctrl-gui/strategy",
      name: "bad",
      strategy: {
        speedCurve: [
          { temp: 50, speed: 0 },
          { temp: 40, speed: 100 },
        ],
      },
    });
    expect(() => parseImport(bad)).toThrow(/strictly ascending/);
  });

  it("rejects curve points with missing fields", () => {
    const bad = JSON.stringify({
      format: "fw-fanctrl-gui/strategy",
      name: "bad",
      strategy: { speedCurve: [{ temp: 50 }] },
    });
    expect(() => parseImport(bad)).toThrow(/missing temp or speed/);
  });

  it("rejects configs whose default strategy is missing", () => {
    const bad = JSON.stringify({
      defaultStrategy: "gone",
      strategyOnDischarging: "",
      strategies: { lazy: { speedCurve: [{ temp: 0, speed: 0 }] } },
    });
    expect(() => parseImport(bad)).toThrow(/'gone' is not in the config/);
  });

  it("rejects configs whose discharging strategy is missing", () => {
    const bad = JSON.stringify({
      defaultStrategy: "lazy",
      strategyOnDischarging: "gone",
      strategies: { lazy: { speedCurve: [{ temp: 0, speed: 0 }] } },
    });
    expect(() => parseImport(bad)).toThrow(/Discharging strategy 'gone'/);
  });

  it("rejects non-positive strategy settings", () => {
    const bad = JSON.stringify({
      format: "fw-fanctrl-gui/strategy",
      name: "bad",
      strategy: { fanSpeedUpdateFrequency: 0, speedCurve: [{ temp: 0, speed: 0 }] },
    });
    expect(() => parseImport(bad)).toThrow(/positive number/);
  });
});

describe("importStrategy", () => {
  it("adds the strategy under its own name when free", () => {
    const result = importStrategy(sampleConfig(), "cool", strategy);
    expect(result.name).toBe("cool");
    expect(result.config.strategies.cool).toEqual(strategy);
  });

  it("renames on collision instead of overwriting", () => {
    const config = sampleConfig();
    const result = importStrategy(config, "quiet", strategy);
    expect(result.name).toBe("quiet-2");
    expect(result.config.strategies.quiet).toEqual(config.strategies.quiet);
    expect(result.config.strategies["quiet-2"]).toEqual(strategy);
  });
});
