import { useCallback, useState } from "react";
import { CurveChart } from "../components/CurveChart";
import { StrategySidebar } from "../components/StrategySidebar";
import { Banner, Button, Card } from "../components/ui";
import { updateStrategy } from "../lib/config";
import { curveWarnings } from "../lib/curve";
import { api } from "../lib/ipc";
import { exportConfig, exportStrategy, importStrategy, parseImport } from "../lib/porting";
import type { FanctrlConfig, TelemetrySnapshot } from "../lib/types";

interface CurveEditorPageProps {
  telemetry: TelemetrySnapshot | null;
  /** App-level charging strategy assignment; applies immediately. */
  chargingStrategy: string;
  onSetCharging: (name: string) => void;
}

const asJson = (config: FanctrlConfig | null) => JSON.stringify(config);

/**
 * Fan curve editor: strategy sidebar, draggable chart, strategy fields, and an
 * explicit apply/revert flow with external-change detection.
 */
export function CurveEditorPage({
  telemetry,
  chargingStrategy,
  onSetCharging,
}: CurveEditorPageProps) {
  const serviceConfig = telemetry?.state?.configuration.data ?? null;

  // `baseline` is the service config the draft was branched from.
  const [baseline, setBaseline] = useState<FanctrlConfig | null>(null);
  const [draft, setDraft] = useState<FanctrlConfig | null>(null);
  const [selected, setSelected] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [applying, setApplying] = useState(false);

  const dirty = draft !== null && asJson(draft) !== asJson(baseline);
  const externallyChanged =
    serviceConfig !== null && baseline !== null && asJson(serviceConfig) !== asJson(baseline);

  const resetTo = useCallback((config: FanctrlConfig) => {
    setBaseline(config);
    setDraft(config);
    setSelected((current) => (current in config.strategies ? current : config.defaultStrategy));
  }, []);

  // Follow the service config until the user starts editing; afterwards only
  // an explicit reload/revert may replace the draft. Adjusting state during
  // render (guarded) is the React-recommended pattern for prop-driven resets.
  if (serviceConfig !== null && (draft === null || (!dirty && externallyChanged))) {
    resetTo(serviceConfig);
    return null;
  }

  if (draft === null || !(selected in draft.strategies)) {
    return (
      <Card>
        <p className="text-sm text-zinc-500">Waiting for the fw-fanctrl service configuration...</p>
      </Card>
    );
  }

  const strategy = draft.strategies[selected];
  const warnings = curveWarnings(strategy.speedCurve);
  const liveState = telemetry?.state ?? null;
  const liveTemp =
    liveState !== null && selected === liveState.strategy
      ? liveState.effectiveTemperature
      : undefined;

  const updateDraft = (config: FanctrlConfig, nextSelected?: string) => {
    setDraft(config);
    if (nextSelected !== undefined) setSelected(nextSelected);
    setError(null);
  };

  const reportError = (e: unknown) => {
    setError(e instanceof Error ? e.message : typeof e === "string" ? e : String(e));
  };

  const handleImport = () => {
    api
      .openJsonFile()
      .then((text) => {
        if (text === null) return;
        const payload = parseImport(text);
        if (payload.kind === "strategy") {
          const result = importStrategy(draft, payload.name, payload.strategy);
          updateDraft(result.config, result.name);
        } else {
          updateDraft(payload.config, payload.config.defaultStrategy);
        }
      })
      .catch(reportError);
  };

  const handleExportSelected = () => {
    api.saveJsonFile(`${selected}.json`, exportStrategy(selected, strategy)).catch(reportError);
  };

  const handleExportAll = () => {
    api.saveJsonFile("fw-fanctrl-config.json", exportConfig(draft)).catch(reportError);
  };

  const handleApply = () => {
    setApplying(true);
    setError(null);
    api
      .applyConfig(draft)
      .then(() => {
        setBaseline(draft);
      })
      .catch((e: unknown) => {
        setError(typeof e === "string" ? e : String(e));
      })
      .finally(() => {
        setApplying(false);
      });
  };

  const numberField = (
    label: string,
    value: number | undefined,
    onValue: (value: number | undefined) => void,
  ) => (
    <label className="flex items-center gap-2 text-sm">
      <span className="w-44 text-zinc-600 dark:text-zinc-300">{label}</span>
      <input
        type="number"
        min="1"
        max="600"
        className="w-24"
        value={value ?? ""}
        onChange={(e) => {
          const raw = e.target.value;
          onValue(raw === "" ? undefined : Number(raw));
        }}
      />
    </label>
  );

  return (
    <div className="flex flex-col gap-3">
      {externallyChanged && dirty && (
        <Banner tone="warning">
          The configuration changed outside this editor.{" "}
          <Button
            variant="ghost"
            onClick={() => {
              resetTo(serviceConfig);
            }}
          >
            Discard my edits and reload
          </Button>
        </Banner>
      )}
      {error !== null && <Banner tone="error">{error}</Banner>}
      {warnings.map((warning) => (
        <Banner key={warning} tone="warning">
          {warning}
        </Banner>
      ))}

      <div className="flex gap-4">
        <StrategySidebar
          config={draft}
          selected={selected}
          onSelect={setSelected}
          onChange={updateDraft}
          onError={setError}
          chargingStrategy={chargingStrategy}
          onSetCharging={onSetCharging}
          onImport={handleImport}
          onExportSelected={handleExportSelected}
          onExportAll={handleExportAll}
        />

        <div className="flex min-w-0 grow flex-col gap-3">
          <Card>
            <CurveChart
              curve={strategy.speedCurve}
              liveTemp={liveTemp}
              onChange={(speedCurve) => {
                updateDraft(updateStrategy(draft, selected, { ...strategy, speedCurve }));
              }}
            />
            <p className="mt-1 text-xs text-zinc-500 dark:text-zinc-400">
              Drag points to shape the curve. Double-click the chart to add a point; right-click a
              point to type exact values or delete it.
            </p>
          </Card>

          <Card title="Strategy settings">
            <div className="flex flex-col gap-2">
              {numberField("Update frequency (s)", strategy.fanSpeedUpdateFrequency, (value) => {
                updateDraft(
                  updateStrategy(draft, selected, {
                    ...strategy,
                    fanSpeedUpdateFrequency: value,
                  }),
                );
              })}
              {numberField("Moving average window (s)", strategy.movingAverageInterval, (value) => {
                updateDraft(
                  updateStrategy(draft, selected, {
                    ...strategy,
                    movingAverageInterval: value,
                  }),
                );
              })}
            </div>
          </Card>

          <div className="flex items-center gap-2">
            <Button variant="primary" disabled={!dirty || applying} onClick={handleApply}>
              {applying ? "Applying..." : "Apply configuration"}
            </Button>
            <Button
              disabled={!dirty || baseline === null}
              onClick={() => {
                if (baseline !== null) resetTo(baseline);
              }}
            >
              Revert
            </Button>
            {dirty && <span className="text-xs text-zinc-500">Unsaved changes</span>}
          </div>
        </div>
      </div>
    </div>
  );
}
