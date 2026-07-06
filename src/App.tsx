import { useEffect, useRef, useState } from "react";
import { GearBackdrop } from "./components/GearBackdrop";
import { Banner } from "./components/ui";
import { useSettings } from "./hooks/useSettings";
import { useTelemetry } from "./hooks/useTelemetry";
import { useTelemetryHistory } from "./hooks/useTelemetryHistory";
import { useTheme } from "./hooks/useTheme";
import { AboutPage } from "./pages/AboutPage";
import { CurveEditorPage } from "./pages/CurveEditorPage";
import { DashboardPage } from "./pages/DashboardPage";
import { ServicePage } from "./pages/ServicePage";
import { SettingsPage } from "./pages/SettingsPage";

type Tab = "dashboard" | "curves" | "service" | "settings" | "about";

const TABS: { id: Tab; label: string }[] = [
  { id: "dashboard", label: "Dashboard" },
  { id: "curves", label: "Fan Curves" },
  { id: "service", label: "Service" },
  { id: "settings", label: "Settings" },
  { id: "about", label: "About" },
];

function App() {
  const [tab, setTab] = useState<Tab>("dashboard");
  const telemetry = useTelemetry();
  // History lives here so it keeps accumulating while other tabs are shown.
  const history = useTelemetryHistory(telemetry);
  const { settings, update, loaded } = useSettings();
  useTheme(settings.theme);
  useInitialWindowVisibility(loaded, settings.startMinimized);

  const probe = telemetry?.probe;

  return (
    <div className="flex h-screen flex-col">
      <GearBackdrop />
      <header className="flex items-center gap-1 border-b border-zinc-200 px-3 py-2 dark:border-zinc-800">
        <h1 className="mr-4 text-base font-semibold">Framework Fan Control</h1>
        <nav className="flex gap-1" aria-label="Pages">
          {TABS.map(({ id, label }) => (
            <button
              key={id}
              type="button"
              onClick={() => {
                setTab(id);
              }}
              className={`rounded-md px-3 py-1.5 text-sm font-medium ${
                tab === id
                  ? "bg-accent-600 text-white"
                  : "text-zinc-600 hover:bg-zinc-200 dark:text-zinc-300 dark:hover:bg-zinc-800"
              }`}
            >
              {label}
            </button>
          ))}
        </nav>
      </header>

      <main className="grow overflow-y-auto p-4">
        {probe !== undefined && probe !== "ready" && tab !== "service" && (
          <div className="mb-3">
            <Banner tone="error">
              fw-fanctrl is unavailable ({probe}). See the{" "}
              <button
                type="button"
                className="underline"
                onClick={() => {
                  setTab("service");
                }}
              >
                Service page
              </button>{" "}
              for details.
            </Banner>
          </div>
        )}

        {tab === "dashboard" && <DashboardPage telemetry={telemetry} history={history} />}
        {tab === "curves" && (
          <CurveEditorPage
            telemetry={telemetry}
            chargingStrategy={settings.chargingStrategy}
            onSetCharging={(name) => {
              update({ chargingStrategy: name });
            }}
          />
        )}
        {tab === "service" && <ServicePage probe={probe} />}
        {tab === "settings" && (
          <SettingsPage
            settings={settings}
            onUpdate={update}
            config={telemetry?.state?.configuration.data ?? null}
          />
        )}
        {tab === "about" && <AboutPage />}
      </main>
    </div>
  );
}

/**
 * The main window starts hidden (tauri.conf.json); once settings are loaded we
 * show it unless the user prefers starting minimized to the tray.
 */
function useInitialWindowVisibility(loaded: boolean, startMinimized: boolean) {
  const applied = useRef(false);

  useEffect(() => {
    if (!loaded || applied.current) return;
    applied.current = true;
    if (startMinimized) return;

    void import("@tauri-apps/api/window")
      .then(({ getCurrentWindow }) => getCurrentWindow().show())
      .catch(() => undefined);
  }, [loaded, startMinimized]);
}

export default App;
