import { useEffect, useRef, useState } from "react";
import type { CurvePoint } from "../lib/types";
import { Button } from "./ui";

interface CurvePointMenuProps {
  point: CurvePoint;
  /** Position relative to the chart wrapper, in CSS pixels. */
  position: { x: number; y: number };
  canDelete: boolean;
  onSet: (temp: number, speed: number) => void;
  onDelete: () => void;
  onClose: () => void;
}

/**
 * Context menu for a curve point: precise temp/speed entry and delete.
 * Closes on Escape or any click outside the menu.
 */
export function CurvePointMenu({
  point,
  position,
  canDelete,
  onSet,
  onDelete,
  onClose,
}: CurvePointMenuProps) {
  const [temp, setTemp] = useState(String(point.temp));
  const [speed, setSpeed] = useState(String(point.speed));
  const menuRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };
    const onPointerDown = (event: PointerEvent) => {
      if (menuRef.current !== null && !menuRef.current.contains(event.target as Node)) {
        onClose();
      }
    };
    document.addEventListener("keydown", onKeyDown);
    document.addEventListener("pointerdown", onPointerDown);
    return () => {
      document.removeEventListener("keydown", onKeyDown);
      document.removeEventListener("pointerdown", onPointerDown);
    };
  }, [onClose]);

  const submit = () => {
    const parsedTemp = Number(temp);
    const parsedSpeed = Number(speed);
    if (Number.isNaN(parsedTemp) || Number.isNaN(parsedSpeed)) return;
    onSet(parsedTemp, parsedSpeed);
    onClose();
  };

  return (
    <div
      ref={menuRef}
      role="dialog"
      aria-label="Edit curve point"
      className="absolute z-10 flex w-44 flex-col gap-2 rounded-lg border border-zinc-300 bg-white p-2 shadow-lg dark:border-zinc-700 dark:bg-zinc-900"
      style={{ left: position.x, top: position.y }}
    >
      <label className="flex items-center justify-between gap-2 text-xs">
        <span className="text-zinc-600 dark:text-zinc-300">Temp (°C)</span>
        <input
          autoFocus
          aria-label="Point temperature"
          type="number"
          min="0"
          max="100"
          className="w-20"
          value={temp}
          onChange={(e) => {
            setTemp(e.target.value);
          }}
          onKeyDown={(e) => {
            if (e.key === "Enter") submit();
          }}
        />
      </label>
      <label className="flex items-center justify-between gap-2 text-xs">
        <span className="text-zinc-600 dark:text-zinc-300">Speed (%)</span>
        <input
          aria-label="Point speed"
          type="number"
          min="0"
          max="100"
          className="w-20"
          value={speed}
          onChange={(e) => {
            setSpeed(e.target.value);
          }}
          onKeyDown={(e) => {
            if (e.key === "Enter") submit();
          }}
        />
      </label>
      <div className="flex gap-1.5">
        <Button variant="primary" className="grow" onClick={submit}>
          Set
        </Button>
        <Button variant="danger" className="grow" disabled={!canDelete} onClick={onDelete}>
          Delete
        </Button>
      </div>
    </div>
  );
}
