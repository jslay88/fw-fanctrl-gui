import { useCallback, useEffect, useState } from "react";
import { Banner, Button, Card } from "../components/ui";
import { api } from "../lib/ipc";
import type { ProbeStatus, ServiceStatus, UnitAction } from "../lib/types";

interface ServicePageProps {
  probe: ProbeStatus | undefined;
}

const UPSTREAM_URL = "https://github.com/TamtamHero/fw-fanctrl";

/**
 * systemd unit control. Actions run plain systemctl; polkit shows a native
 * authentication dialog when privileges are required.
 */
export function ServicePage({ probe }: ServicePageProps) {
  const [status, setStatus] = useState<ServiceStatus | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [pending, setPending] = useState<UnitAction | null>(null);

  const refresh = useCallback(() => {
    api
      .serviceStatus()
      .then(setStatus)
      .catch((e: unknown) => {
        setError(typeof e === "string" ? e : String(e));
      });
  }, []);

  useEffect(refresh, [refresh]);

  const runAction = (action: UnitAction) => {
    setPending(action);
    setError(null);
    api
      .serviceAction(action)
      .catch((e: unknown) => {
        setError(typeof e === "string" ? e : String(e));
      })
      .finally(() => {
        setPending(null);
        refresh();
      });
  };

  const active = status?.activeState === "active";
  const enabled = status?.enabledState === "enabled";

  const actionButton = (action: UnitAction, label: string, variant?: "danger") => (
    <Button
      variant={variant ?? "secondary"}
      disabled={pending !== null}
      onClick={() => {
        runAction(action);
      }}
    >
      {pending === action ? "Waiting for authorization..." : label}
    </Button>
  );

  return (
    <div className="flex flex-col gap-3">
      {probe === "not-installed" && (
        <Banner tone="error">
          fw-fanctrl is not installed. Install it from{" "}
          <a className="underline" href={UPSTREAM_URL} target="_blank" rel="noreferrer">
            {UPSTREAM_URL}
          </a>{" "}
          and restart this app.
        </Banner>
      )}
      {probe === "unsupported" && (
        <Banner tone="error">
          The installed fw-fanctrl version does not support the JSON API required by this app.
          Please upgrade to a recent release.
        </Banner>
      )}
      {error !== null && <Banner tone="error">{error}</Banner>}
      {status !== null && !active && (
        <Banner tone="warning">
          The fw-fanctrl service is not running. Fan monitoring and control will not work until the
          service is started.
        </Banner>
      )}

      <Card title="Service status">
        {status === null ? (
          <p className="text-sm text-zinc-500">Reading service status...</p>
        ) : (
          <div className="flex flex-col gap-1 text-sm">
            <p>
              State:{" "}
              <span className={active ? "text-green-600 dark:text-green-400" : "text-red-500"}>
                {status.activeState}
              </span>
            </p>
            <p>
              Startup:{" "}
              <span className={enabled ? "text-green-600 dark:text-green-400" : "text-zinc-500"}>
                {status.enabledState}
              </span>
            </p>
          </div>
        )}
      </Card>

      <Card title="Service control">
        <p className="mb-3 text-xs text-zinc-500 dark:text-zinc-400">
          These operations require administrator privileges; your desktop will show an
          authentication dialog.
        </p>
        <div className="flex flex-wrap gap-2">
          {active
            ? actionButton("stop", "Stop service", "danger")
            : actionButton("start", "Start service")}
          {actionButton("restart", "Restart service")}
          {enabled
            ? actionButton("disable", "Disable at boot")
            : actionButton("enable", "Enable at boot")}
          <Button disabled={pending !== null} onClick={refresh}>
            Refresh status
          </Button>
        </div>
      </Card>
    </div>
  );
}
