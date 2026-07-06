import { describe, expect, it } from "vitest";
import {
  addStrategy,
  deleteStrategy,
  duplicateStrategy,
  renameStrategy,
  setDefaultStrategy,
  setDischargingStrategy,
  uniqueName,
  updateStrategy,
} from "./config";
import type { FanctrlConfig } from "./types";

function sampleConfig(): FanctrlConfig {
  return {
    defaultStrategy: "quiet",
    strategyOnDischarging: "lazy",
    strategies: {
      quiet: {
        fanSpeedUpdateFrequency: 3,
        movingAverageInterval: 30,
        speedCurve: [
          { temp: 0, speed: 0 },
          { temp: 85, speed: 100 },
        ],
      },
      lazy: {
        speedCurve: [{ temp: 0, speed: 10 }],
      },
    },
  };
}

describe("uniqueName", () => {
  it("returns the base when free", () => {
    expect(uniqueName(sampleConfig(), "medium")).toBe("medium");
  });

  it("appends a numeric suffix when taken", () => {
    expect(uniqueName(sampleConfig(), "quiet")).toBe("quiet-2");
  });
});

describe("addStrategy", () => {
  it("adds a strategy with a starter curve", () => {
    const next = addStrategy(sampleConfig(), "custom");
    expect(next.strategies.custom.speedCurve.length).toBeGreaterThan(1);
    expect(Object.keys(next.strategies)).toContain("custom");
  });

  it("rejects duplicate and empty names", () => {
    expect(() => addStrategy(sampleConfig(), "quiet")).toThrow(/already exists/);
    expect(() => addStrategy(sampleConfig(), "  ")).toThrow(/must not be empty/);
  });

  it("does not mutate the input config", () => {
    const config = sampleConfig();
    addStrategy(config, "custom");
    expect(Object.keys(config.strategies)).toEqual(["quiet", "lazy"]);
  });
});

describe("duplicateStrategy", () => {
  it("deep-copies the source strategy", () => {
    const config = sampleConfig();
    const next = duplicateStrategy(config, "quiet", "quiet-copy");
    expect(next.strategies["quiet-copy"]).toEqual(config.strategies.quiet);
    expect(next.strategies["quiet-copy"].speedCurve).not.toBe(config.strategies.quiet.speedCurve);
  });

  it("rejects a missing source", () => {
    expect(() => duplicateStrategy(sampleConfig(), "nope", "copy")).toThrow(/does not exist/);
  });
});

describe("renameStrategy", () => {
  it("renames while preserving key order", () => {
    const next = renameStrategy(sampleConfig(), "quiet", "silent");
    expect(Object.keys(next.strategies)).toEqual(["silent", "lazy"]);
  });

  it("updates default and discharging references", () => {
    let next = renameStrategy(sampleConfig(), "quiet", "silent");
    expect(next.defaultStrategy).toBe("silent");
    next = renameStrategy(sampleConfig(), "lazy", "battery");
    expect(next.strategyOnDischarging).toBe("battery");
  });

  it("is a no-op when the name is unchanged", () => {
    const config = sampleConfig();
    expect(renameStrategy(config, "quiet", "quiet")).toBe(config);
  });

  it("rejects collisions", () => {
    expect(() => renameStrategy(sampleConfig(), "quiet", "lazy")).toThrow(/already exists/);
  });
});

describe("deleteStrategy", () => {
  it("deletes an unreferenced strategy", () => {
    const config = setDischargingStrategy(sampleConfig(), "");
    const next = deleteStrategy(config, "lazy");
    expect(Object.keys(next.strategies)).toEqual(["quiet"]);
  });

  it("refuses to delete the default strategy", () => {
    expect(() => deleteStrategy(sampleConfig(), "quiet")).toThrow(/default strategy/);
  });

  it("refuses to delete the discharging strategy", () => {
    expect(() => deleteStrategy(sampleConfig(), "lazy")).toThrow(/discharging strategy/);
  });

  it("refuses to delete the last strategy", () => {
    let config = setDischargingStrategy(sampleConfig(), "");
    config = deleteStrategy(config, "lazy");
    expect(() => deleteStrategy(config, "quiet")).toThrow(/default strategy/);
  });
});

describe("updateStrategy", () => {
  it("replaces strategy contents immutably", () => {
    const config = sampleConfig();
    const next = updateStrategy(config, "lazy", {
      speedCurve: [{ temp: 10, speed: 20 }],
    });
    expect(next.strategies.lazy.speedCurve).toEqual([{ temp: 10, speed: 20 }]);
    expect(config.strategies.lazy.speedCurve).toEqual([{ temp: 0, speed: 10 }]);
  });
});

describe("default and discharging setters", () => {
  it("sets the default strategy", () => {
    expect(setDefaultStrategy(sampleConfig(), "lazy").defaultStrategy).toBe("lazy");
  });

  it("rejects unknown strategies", () => {
    expect(() => setDefaultStrategy(sampleConfig(), "nope")).toThrow(/does not exist/);
    expect(() => setDischargingStrategy(sampleConfig(), "nope")).toThrow(/does not exist/);
  });

  it("allows clearing the discharging strategy", () => {
    expect(setDischargingStrategy(sampleConfig(), "").strategyOnDischarging).toBe("");
  });
});
