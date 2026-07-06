const VIEW_W = 100;
const VIEW_H = 100;

interface SparklineProps {
  values: number[];
  /** Fixed y-axis maximum; defaults to the largest observed value. */
  max?: number;
  label: string;
}

/**
 * Decorative area chart stretched across its parent, meant to sit behind
 * text. Renders nothing until there are two samples to connect.
 */
export function Sparkline({ values, max, label }: SparklineProps) {
  if (values.length < 2) return null;

  const domainMax = Math.max(max ?? Math.max(...values), 1);
  const step = VIEW_W / (values.length - 1);
  const points = values.map((value, i) => {
    const clamped = Math.max(0, Math.min(value / domainMax, 1));
    return `${String(i * step)},${String(VIEW_H - clamped * VIEW_H)}`;
  });

  return (
    <svg
      data-testid={`sparkline-${label}`}
      aria-hidden="true"
      viewBox={`0 0 ${String(VIEW_W)} ${String(VIEW_H)}`}
      preserveAspectRatio="none"
      className="pointer-events-none absolute inset-0 h-full w-full text-accent-500"
    >
      <polygon
        points={`0,${String(VIEW_H)} ${points.join(" ")} ${String(VIEW_W)},${String(VIEW_H)}`}
        className="fill-current opacity-10"
      />
      <polyline
        points={points.join(" ")}
        fill="none"
        stroke="currentColor"
        strokeWidth="1.5"
        vectorEffect="non-scaling-stroke"
        className="opacity-40"
      />
    </svg>
  );
}
