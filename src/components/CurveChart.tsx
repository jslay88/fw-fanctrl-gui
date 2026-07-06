import {
  useRef,
  useState,
  type MouseEvent as ReactMouseEvent,
  type PointerEvent as ReactPointerEvent,
} from "react";
import { addPoint, movePoint, removePoint, speedAt } from "../lib/curve";
import type { CurvePoint } from "../lib/types";
import { clientToChart, MARGIN, speedToY, tempToX, VIEW_HEIGHT, VIEW_WIDTH } from "./chart";

interface CurveChartProps {
  curve: CurvePoint[];
  onChange: (curve: CurvePoint[]) => void;
  /** Current effective temperature, drawn as a live marker. */
  liveTemp?: number;
  disabled?: boolean;
}

const GRID_STEP = 20;
const gridValues = Array.from({ length: 100 / GRID_STEP + 1 }, (_, i) => i * GRID_STEP);

/**
 * Interactive SVG fan curve: drag points, double-click the plot to add one,
 * double-click a point to remove it.
 */
export function CurveChart({ curve, onChange, liveTemp, disabled = false }: CurveChartProps) {
  const svgRef = useRef<SVGSVGElement>(null);
  const [dragIndex, setDragIndex] = useState<number | null>(null);

  const startDrag = (index: number) => (event: ReactPointerEvent<SVGCircleElement>) => {
    if (disabled) return;
    try {
      event.currentTarget.setPointerCapture(event.pointerId);
    } catch {
      // jsdom does not implement pointer capture; dragging still works.
    }
    setDragIndex(index);
  };

  const handlePointerMove = (event: ReactPointerEvent<SVGSVGElement>) => {
    if (dragIndex === null || disabled || !svgRef.current) return;
    const { temp, speed } = clientToChart(svgRef.current, event.clientX, event.clientY);
    onChange(movePoint(curve, dragIndex, temp, speed));
  };

  const endDrag = () => {
    setDragIndex(null);
  };

  const handleDoubleClick = (event: ReactMouseEvent<SVGSVGElement>) => {
    if (disabled || !svgRef.current) return;
    if ((event.target as SVGElement).dataset.pointIndex !== undefined) return;
    const { temp, speed } = clientToChart(svgRef.current, event.clientX, event.clientY);
    onChange(addPoint(curve, temp, speed));
  };

  const removeAt = (index: number) => (event: ReactMouseEvent<SVGCircleElement>) => {
    event.stopPropagation();
    if (!disabled) onChange(removePoint(curve, index));
  };

  const path = curvePath(curve);
  const liveX = liveTemp !== undefined ? tempToX(Math.min(100, Math.max(0, liveTemp))) : null;
  const liveY = liveTemp !== undefined ? speedToY(speedAt(curve, liveTemp)) : null;

  return (
    <svg
      ref={svgRef}
      role="img"
      aria-label="Fan curve editor"
      viewBox={`0 0 ${String(VIEW_WIDTH)} ${String(VIEW_HEIGHT)}`}
      className="w-full select-none touch-none"
      onPointerMove={handlePointerMove}
      onPointerUp={endDrag}
      onPointerLeave={endDrag}
      onDoubleClick={handleDoubleClick}
    >
      {gridValues.map((value) => (
        <g key={value} className="stroke-zinc-300 dark:stroke-zinc-800" strokeWidth="1">
          <line
            x1={tempToX(value)}
            y1={MARGIN.top}
            x2={tempToX(value)}
            y2={VIEW_HEIGHT - MARGIN.bottom}
          />
          <line
            x1={MARGIN.left}
            y1={speedToY(value)}
            x2={VIEW_WIDTH - MARGIN.right}
            y2={speedToY(value)}
          />
        </g>
      ))}

      {gridValues.map((value) => (
        <g key={value} className="fill-zinc-500 dark:fill-zinc-400" fontSize="11">
          <text x={tempToX(value)} y={VIEW_HEIGHT - MARGIN.bottom + 16} textAnchor="middle">
            {value}°
          </text>
          <text x={MARGIN.left - 8} y={speedToY(value) + 4} textAnchor="end">
            {value}%
          </text>
        </g>
      ))}

      {liveX !== null && liveY !== null && (
        <g data-testid="live-marker">
          <line
            x1={liveX}
            y1={MARGIN.top}
            x2={liveX}
            y2={VIEW_HEIGHT - MARGIN.bottom}
            className="stroke-amber-500"
            strokeWidth="1.5"
            strokeDasharray="4 3"
          />
          <circle cx={liveX} cy={liveY} r="5" className="fill-amber-500" />
        </g>
      )}

      <path d={path} fill="none" strokeWidth="2.5" className="stroke-sky-500 dark:stroke-sky-400" />

      {curve.map((point, index) => (
        <circle
          key={index}
          data-point-index={index}
          data-testid={`curve-point-${String(index)}`}
          cx={tempToX(point.temp)}
          cy={speedToY(point.speed)}
          r="8"
          className={
            disabled
              ? "fill-zinc-400"
              : "cursor-grab fill-sky-600 hover:fill-sky-400 dark:fill-sky-300"
          }
          onPointerDown={startDrag(index)}
          onDoubleClick={removeAt(index)}
        >
          <title>{`${String(point.temp)}°C - ${String(point.speed)}%`}</title>
        </circle>
      ))}
    </svg>
  );
}

/** Builds the polyline path, extended flat to both chart edges. */
function curvePath(curve: CurvePoint[]): string {
  if (curve.length === 0) return "";
  const first = curve[0];
  const last = curve[curve.length - 1];
  const segments = [
    `M ${String(tempToX(0))} ${String(speedToY(first.speed))}`,
    ...curve.map((p) => `L ${String(tempToX(p.temp))} ${String(speedToY(p.speed))}`),
    `L ${String(tempToX(100))} ${String(speedToY(last.speed))}`,
  ];
  return segments.join(" ");
}
