/**
 * Pure fan-curve math used by the editor. Curves are arrays of points with
 * strictly ascending temperatures; every function returns a new array.
 */

import type { CurvePoint } from "./types";

export const MIN_TEMP = 0;
export const MAX_TEMP = 100;
export const MIN_SPEED = 0;
export const MAX_SPEED = 100;

const clamp = (value: number, min: number, max: number): number =>
  Math.min(max, Math.max(min, Math.round(value)));

/**
 * Moves a point to the requested position, clamping the temperature between
 * its neighbors (keeping temps strictly ascending) and both axes into range.
 */
export function movePoint(
  curve: CurvePoint[],
  index: number,
  temp: number,
  speed: number,
): CurvePoint[] {
  if (index < 0 || index >= curve.length) return curve;

  const lower = index > 0 ? curve[index - 1].temp + 1 : MIN_TEMP;
  const upper = index < curve.length - 1 ? curve[index + 1].temp - 1 : MAX_TEMP;

  const next = [...curve];
  next[index] = {
    temp: clamp(temp, lower, Math.max(lower, upper)),
    speed: clamp(speed, MIN_SPEED, MAX_SPEED),
  };
  return next;
}

/**
 * Inserts a point at the given position, nudging the temperature to the
 * nearest free integer. Returns the original curve when no slot is free.
 */
export function addPoint(curve: CurvePoint[], temp: number, speed: number): CurvePoint[] {
  const target = findFreeTemp(curve, clamp(temp, MIN_TEMP, MAX_TEMP));
  if (target === null) return curve;

  const point: CurvePoint = { temp: target, speed: clamp(speed, MIN_SPEED, MAX_SPEED) };
  const next = [...curve, point];
  next.sort((a, b) => a.temp - b.temp);
  return next;
}

/**
 * Sets a point to exact user-entered values. Unlike [`movePoint`] the
 * temperature is not constrained by neighbors: the curve is re-sorted so
 * temps stay ascending, and colliding temps are nudged to the nearest free
 * integer instead of blocking the edit.
 */
export function setPoint(
  curve: CurvePoint[],
  index: number,
  temp: number,
  speed: number,
): CurvePoint[] {
  if (index < 0 || index >= curve.length) return curve;

  const rest = curve.filter((_, i) => i !== index);
  const target = findFreeTemp(rest, clamp(temp, MIN_TEMP, MAX_TEMP));
  if (target === null) return curve;

  const next = [...rest, { temp: target, speed: clamp(speed, MIN_SPEED, MAX_SPEED) }];
  next.sort((a, b) => a.temp - b.temp);
  return next;
}

/** Removes a point; the curve always keeps at least one point. */
export function removePoint(curve: CurvePoint[], index: number): CurvePoint[] {
  if (curve.length <= 1 || index < 0 || index >= curve.length) return curve;
  return curve.filter((_, i) => i !== index);
}

/** Linear interpolation of fan speed at a temperature, matching fw-fanctrl. */
export function speedAt(curve: CurvePoint[], temp: number): number {
  if (curve.length === 0) return 0;
  const first = curve[0];
  if (temp <= first.temp) return first.speed;

  for (let i = 1; i < curve.length; i++) {
    const prev = curve[i - 1];
    const point = curve[i];
    if (temp <= point.temp) {
      const span = point.temp - prev.temp;
      const ratio = span === 0 ? 0 : (temp - prev.temp) / span;
      return Math.round(prev.speed + ratio * (point.speed - prev.speed));
    }
  }
  return curve[curve.length - 1].speed;
}

/**
 * Non-blocking sanity warnings: curves that stay dangerously slow when hot,
 * or run flat out at idle temperatures.
 */
export function curveWarnings(curve: CurvePoint[]): string[] {
  if (curve.length === 0) return [];
  const warnings: string[] = [];

  if (speedAt(curve, 85) < 50) {
    warnings.push(
      "Fan speed stays below 50% at 85\u00B0C; the system may overheat under sustained load.",
    );
  }
  if (speedAt(curve, 40) >= 100) {
    warnings.push("Fan runs at 100% at idle temperatures; this will be loud.");
  }
  return warnings;
}

/** True when temps are strictly ascending and all values are in range. */
export function isValidCurve(curve: CurvePoint[]): boolean {
  if (curve.length === 0) return false;
  return curve.every((point, i) => {
    const inRange =
      point.temp >= MIN_TEMP &&
      point.temp <= MAX_TEMP &&
      point.speed >= MIN_SPEED &&
      point.speed <= MAX_SPEED;
    const ascending = i === 0 || point.temp > curve[i - 1].temp;
    return inRange && ascending;
  });
}

/** Finds the closest unoccupied integer temperature, preferring the target. */
function findFreeTemp(curve: CurvePoint[], target: number): number | null {
  const taken = new Set(curve.map((p) => p.temp));
  for (let offset = 0; offset <= MAX_TEMP; offset++) {
    for (const candidate of [target + offset, target - offset]) {
      if (candidate >= MIN_TEMP && candidate <= MAX_TEMP && !taken.has(candidate)) {
        return candidate;
      }
    }
  }
  return null;
}
