import { describe, expect, it } from "vitest";
import {
  addPoint,
  curveWarnings,
  isValidCurve,
  movePoint,
  removePoint,
  setPoint,
  speedAt,
} from "./curve";
import type { CurvePoint } from "./types";

const curve: CurvePoint[] = [
  { temp: 0, speed: 0 },
  { temp: 60, speed: 20 },
  { temp: 85, speed: 100 },
];

describe("movePoint", () => {
  it("moves a point within its neighbor bounds", () => {
    const next = movePoint(curve, 1, 70, 40);
    expect(next[1]).toEqual({ temp: 70, speed: 40 });
    expect(next).not.toBe(curve);
  });

  it("clamps temperature between neighbors to stay strictly ascending", () => {
    expect(movePoint(curve, 1, 0, 20)[1].temp).toBe(1);
    expect(movePoint(curve, 1, 90, 20)[1].temp).toBe(84);
  });

  it("clamps first and last points to the axis range", () => {
    expect(movePoint(curve, 0, -10, -5)[0]).toEqual({ temp: 0, speed: 0 });
    expect(movePoint(curve, 2, 200, 150)[2]).toEqual({ temp: 100, speed: 100 });
  });

  it("rounds fractional drag positions", () => {
    const next = movePoint(curve, 1, 64.7, 33.2);
    expect(next[1]).toEqual({ temp: 65, speed: 33 });
  });

  it("returns the curve unchanged for an invalid index", () => {
    expect(movePoint(curve, 9, 50, 50)).toBe(curve);
  });
});

describe("setPoint", () => {
  it("sets exact values in place", () => {
    const next = setPoint(curve, 1, 65, 35);
    expect(next).toEqual([
      { temp: 0, speed: 0 },
      { temp: 65, speed: 35 },
      { temp: 85, speed: 100 },
    ]);
  });

  it("reorders when the new temp crosses other points", () => {
    const next = setPoint(curve, 1, 95, 100);
    expect(next.map((p) => p.temp)).toEqual([0, 85, 95]);
    expect(next[2]).toEqual({ temp: 95, speed: 100 });
  });

  it("nudges to a free temp instead of colliding", () => {
    const next = setPoint(curve, 1, 85, 50);
    expect(next.map((p) => p.temp)).toEqual([0, 85, 86]);
    expect(next[2]).toEqual({ temp: 86, speed: 50 });
  });

  it("clamps out-of-range values", () => {
    const next = setPoint(curve, 1, 200, -10);
    expect(next[next.length - 1]).toEqual({ temp: 100, speed: 0 });
  });

  it("returns the curve unchanged for an invalid index", () => {
    expect(setPoint(curve, 9, 50, 50)).toBe(curve);
  });
});

describe("addPoint", () => {
  it("inserts a point in sorted position", () => {
    const next = addPoint(curve, 30, 10);
    expect(next.map((p) => p.temp)).toEqual([0, 30, 60, 85]);
  });

  it("nudges to a free temperature when the target is taken", () => {
    const next = addPoint(curve, 60, 50);
    expect(next).toHaveLength(4);
    expect(new Set(next.map((p) => p.temp)).size).toBe(4);
  });

  it("returns the original curve when every temperature is taken", () => {
    const full: CurvePoint[] = Array.from({ length: 101 }, (_, temp) => ({
      temp,
      speed: 50,
    }));
    expect(addPoint(full, 50, 50)).toBe(full);
  });
});

describe("removePoint", () => {
  it("removes the point at the index", () => {
    expect(removePoint(curve, 1).map((p) => p.temp)).toEqual([0, 85]);
  });

  it("refuses to remove the last remaining point", () => {
    const single = [{ temp: 0, speed: 0 }];
    expect(removePoint(single, 0)).toBe(single);
  });

  it("ignores invalid indices", () => {
    expect(removePoint(curve, 42)).toBe(curve);
  });
});

describe("speedAt", () => {
  it("interpolates linearly between points", () => {
    expect(speedAt(curve, 72.5)).toBe(60);
  });

  it("clamps below the first and above the last point", () => {
    expect(speedAt(curve, -20)).toBe(0);
    expect(speedAt(curve, 99)).toBe(100);
  });

  it("returns 0 for an empty curve", () => {
    expect(speedAt([], 50)).toBe(0);
  });
});

describe("curveWarnings", () => {
  it("returns nothing for a sane curve", () => {
    expect(curveWarnings(curve)).toEqual([]);
  });

  it("warns when the curve stays slow at high temperature", () => {
    const lazy: CurvePoint[] = [
      { temp: 0, speed: 0 },
      { temp: 100, speed: 30 },
    ];
    expect(curveWarnings(lazy)).toEqual([expect.stringContaining("overheat") as unknown as string]);
  });

  it("warns when the fan runs flat out at idle", () => {
    const loud: CurvePoint[] = [{ temp: 0, speed: 100 }];
    expect(curveWarnings(loud)).toEqual([expect.stringContaining("loud") as unknown as string]);
  });

  it("returns nothing for an empty curve", () => {
    expect(curveWarnings([])).toEqual([]);
  });
});

describe("isValidCurve", () => {
  it("accepts strictly ascending in-range curves", () => {
    expect(isValidCurve(curve)).toBe(true);
  });

  it("rejects empty curves", () => {
    expect(isValidCurve([])).toBe(false);
  });

  it("rejects duplicate or descending temperatures", () => {
    expect(
      isValidCurve([
        { temp: 50, speed: 10 },
        { temp: 50, speed: 20 },
      ]),
    ).toBe(false);
  });

  it("rejects out-of-range values", () => {
    expect(isValidCurve([{ temp: 120, speed: 10 }])).toBe(false);
    expect(isValidCurve([{ temp: 10, speed: 120 }])).toBe(false);
  });
});
