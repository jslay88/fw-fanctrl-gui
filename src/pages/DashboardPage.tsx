import { useState } from "react";
import { Sparkline } from "../components/Sparkline";
import { Banner, Button, Card } from "../components/ui";
import type { TelemetryHistory } from "../hooks/useTelemetryHistory";
import { api } from "../lib/ipc";
import type { TelemetrySnapshot } from "../lib/types";

interface DashboardPageProps {
  telemetry: TelemetrySnapshot | null;
  history: TelemetryHistory;
}

const POWER_LABELS: Record<string, string> = {
  charging: "Charging",
  discharging: "On battery",
  "ac-idle": "On AC",
};

/** Live status: strategy, temperatures, fan speed/RPM, and quick controls. */
export function DashboardPage({ telemetry, history }: DashboardPageProps) {
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const state = telemetry?.state ?? null;

  if (state === null) {
    return (
      <Card>
        <p className="text-sm text-zinc-500">
          {telemetry?.error ?? "Waiting for the fw-fanctrl service..."}
        </p>
      </Card>
    );
  }

  const run = (operation: () => Promise<void>) => {
    setBusy(true);
    setError(null);
    operation()
      .catch((e: unknown) => {
        setError(typeof e === "string" ? e : String(e));
      })
      .finally(() => {
        setBusy(false);
      });
  };

  const strategies = Object.keys(state.configuration.data.strategies);

  return (
    <div className="flex flex-col gap-3">
      {error !== null && <Banner tone="error">{error}</Banner>}
      {!state.active && (
        <Banner tone="warning">Fan control is paused; the EC is using its default behavior.</Banner>
      )}

      <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
        <Metric
          label="Temperature"
          value={`${state.temperature.toFixed(1)}°C`}
          detail={`avg ${state.movingAverageTemperature.toFixed(1)}°C`}
          history={history.temperature}
          historyMax={100}
        />
        <Metric
          label="Effective temp"
          value={`${state.effectiveTemperature.toFixed(1)}°C`}
          detail="used for the curve"
          history={history.effectiveTemperature}
          historyMax={100}
        />
        <Metric
          label="Fan speed"
          value={`${String(Math.round(state.speed))}%`}
          detail="target"
          history={history.speed}
          historyMax={100}
        />
        <Metric
          label="Fan RPM"
          value={
            telemetry !== null && telemetry.fanRpms.length > 0
              ? telemetry.fanRpms.map((rpm) => String(rpm)).join(" / ")
              : "n/a"
          }
          detail={
            telemetry !== null && telemetry.fanRpms.length > 1
              ? `${String(telemetry.fanRpms.length)} fans`
              : "measured"
          }
          history={history.rpm}
        />
      </div>

      <Card title="Active strategy">
        <div className="flex flex-col gap-3">
          <div className="flex flex-wrap items-center gap-2">
            <select
              aria-label="Strategy"
              className="min-w-32"
              value={state.strategy}
              disabled={busy}
              onChange={(e) => {
                run(() => api.setStrategy(e.target.value));
              }}
            >
              {strategies.map((name) => (
                <option key={name} value={name}>
                  {name}
                </option>
              ))}
            </select>

            {state.default ? (
              <span className="text-xs text-zinc-500">default strategy</span>
            ) : (
              <Button
                disabled={busy}
                onClick={() => {
                  run(() => api.resetStrategy());
                }}
              >
                Reset to default
              </Button>
            )}
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <Button
              disabled={busy}
              onClick={() => {
                run(() => (state.active ? api.pause() : api.resume()));
              }}
            >
              {state.active ? "Pause fan control" : "Resume fan control"}
            </Button>
            {telemetry !== null && telemetry.power !== "unknown" && (
              <span className="text-xs text-zinc-500">{POWER_LABELS[telemetry.power]}</span>
            )}
          </div>
        </div>
      </Card>
    </div>
  );
}

interface MetricProps {
  label: string;
  value: string;
  detail: string;
  history: number[];
  /** Fixed axis maximum (e.g. 100 for percentages); omit for auto-scale. */
  historyMax?: number;
}

function Metric({ label, value, detail, history, historyMax }: MetricProps) {
  return (
    <Card className="relative overflow-hidden">
      <Sparkline values={history} max={historyMax} label={label} />
      <div className="relative">
        <p className="text-xs font-medium tracking-wide text-zinc-500 uppercase dark:text-zinc-400">
          {label}
        </p>
        <p className="mt-1 text-2xl font-semibold">{value}</p>
        <p className="text-xs text-zinc-500 dark:text-zinc-400">{detail}</p>
      </div>
    </Card>
  );
}
