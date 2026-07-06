/** SVG coordinate mapping for the curve chart, shared by render and drag code. */

import { MAX_SPEED, MAX_TEMP } from "../lib/curve";

export const VIEW_WIDTH = 640;
export const VIEW_HEIGHT = 400;
export const MARGIN = { left: 44, right: 16, top: 16, bottom: 36 } as const;

const plotWidth = VIEW_WIDTH - MARGIN.left - MARGIN.right;
const plotHeight = VIEW_HEIGHT - MARGIN.top - MARGIN.bottom;

export const tempToX = (temp: number): number => MARGIN.left + (temp / MAX_TEMP) * plotWidth;

export const speedToY = (speed: number): number =>
  VIEW_HEIGHT - MARGIN.bottom - (speed / MAX_SPEED) * plotHeight;

export const xToTemp = (x: number): number => ((x - MARGIN.left) / plotWidth) * MAX_TEMP;

export const yToSpeed = (y: number): number =>
  ((VIEW_HEIGHT - MARGIN.bottom - y) / plotHeight) * MAX_SPEED;

/** Converts a pointer event's client position into chart temp/speed coords. */
export function clientToChart(
  svg: SVGSVGElement,
  clientX: number,
  clientY: number,
): { temp: number; speed: number } {
  const rect = svg.getBoundingClientRect();
  const scaleX = rect.width > 0 ? VIEW_WIDTH / rect.width : 1;
  const scaleY = rect.height > 0 ? VIEW_HEIGHT / rect.height : 1;
  return {
    temp: xToTemp((clientX - rect.left) * scaleX),
    speed: yToSpeed((clientY - rect.top) * scaleY),
  };
}
