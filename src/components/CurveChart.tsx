import {
  useRef,
  useState,
  type MouseEvent as ReactMouseEvent,
  type PointerEvent as ReactPointerEvent,
} from "react";
import { addPoint, movePoint, removePoint, setPoint, speedAt } from "../lib/curve";
import type { CurvePoint } from "../lib/types";
import { clientToChart, MARGIN, speedToY, tempToX, VIEW_HEIGHT, VIEW_WIDTH } from "./chart";
import { CurvePointMenu } from "./CurvePointMenu";

interface CurveChartProps {
  curve: CurvePoint[];
  onChange: (curve: CurvePoint[]) => void;
  /** Current effective temperature, drawn as a live marker. */
  liveTemp?: number;
  disabled?: boolean;
}

/** Rendered footprint of `CurvePointMenu` (w-44 plus borders), used for clamping. */
const MENU_SIZE = { width: 178, height: 134 };

const GRID_STEP = 20;
const gridValues = Array.from({ length: 100 / GRID_STEP + 1 }, (_, i) => i * GRID_STEP);

/**
 * Interactive SVG fan curve: drag points, double-click the plot to add one,
 * double-click a point to remove it, right-click a point for precise entry.
 */
export function CurveChart({ curve, onChange, liveTemp, disabled = false }: CurveChartProps) {
  const svgRef = useRef<SVGSVGElement>(null);
  const wrapperRef = useRef<HTMLDivElement>(null);
  const [dragIndex, setDragIndex] = useState<number | null>(null);
  const [menu, setMenu] = useState<{ index: number; x: number; y: number } | null>(null);

  const openMenu = (index: number) => (event: ReactMouseEvent<SVGCircleElement>) => {
    event.preventDefault();
    event.stopPropagation();
    if (disabled || !wrapperRef.current) return;
    const bounds = wrapperRef.current.getBoundingClientRect();
    // Keep the menu inside the chart so it is never clipped by the window.
    const x = Math.max(0, Math.min(event.clientX - bounds.left, bounds.width - MENU_SIZE.width));
    const y = Math.max(0, Math.min(event.clientY - bounds.top, bounds.height - MENU_SIZE.height));
    setMenu({ index, x, y });
  };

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
    <div ref={wrapperRef} className="relative">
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

        <path
          d={path}
          fill="none"
          strokeWidth="2.5"
          className="stroke-accent-500 dark:stroke-accent-400"
        />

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
                : "cursor-grab fill-accent-600 hover:fill-accent-400 dark:fill-accent-300"
            }
            onPointerDown={startDrag(index)}
            onDoubleClick={removeAt(index)}
            onContextMenu={openMenu(index)}
          >
            <title>{`${String(point.temp)}°C - ${String(point.speed)}%`}</title>
          </circle>
        ))}
      </svg>

      {menu !== null && menu.index < curve.length && (
        <CurvePointMenu
          point={curve[menu.index]}
          position={{ x: menu.x, y: menu.y }}
          canDelete={curve.length > 1}
          onSet={(temp, speed) => {
            onChange(setPoint(curve, menu.index, temp, speed));
          }}
          onDelete={() => {
            onChange(removePoint(curve, menu.index));
            setMenu(null);
          }}
          onClose={() => {
            setMenu(null);
          }}
        />
      )}
    </div>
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
