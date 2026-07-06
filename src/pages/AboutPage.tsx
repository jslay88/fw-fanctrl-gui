import { useEffect, useState } from "react";
import { Card } from "../components/ui";

const REPO_URL = "https://github.com/jslay88/fw-fanctrl-gui";
const UPSTREAM_URL = "https://github.com/TamtamHero/fw-fanctrl";

/** App identity, version, license, and useful links. */
export function AboutPage() {
  const version = useAppVersion();

  return (
    <div className="flex max-w-xl flex-col gap-3">
      <Card>
        <div className="flex flex-col gap-1">
          <h2 className="text-lg font-semibold">Framework Fan Control</h2>
          <p className="text-sm text-zinc-500 dark:text-zinc-400">
            {version !== null ? `Version ${version}` : "Version unavailable"}
          </p>
          <p className="mt-2 text-sm">
            A desktop companion for fw-fanctrl on Framework laptops: edit fan curves graphically,
            watch live temperatures and fan speeds, switch strategies from the tray, and manage the
            service.
          </p>
        </div>
      </Card>

      <Card title="Links">
        <ul className="flex flex-col gap-1.5 text-sm">
          <li>
            <ExternalLink href={REPO_URL}>Project homepage</ExternalLink>
          </li>
          <li>
            <ExternalLink href={`${REPO_URL}/issues`}>Report an issue</ExternalLink>
          </li>
          <li>
            <ExternalLink href={`${REPO_URL}/releases`}>Release notes</ExternalLink>
          </li>
          <li>
            <ExternalLink href={UPSTREAM_URL}>
              fw-fanctrl (the service this app controls)
            </ExternalLink>
          </li>
        </ul>
      </Card>

      <Card title="License">
        <p className="text-sm">
          Released under the MIT License. Copyright &copy; 2026 jslay. This project is not
          affiliated with Framework Computer Inc.
        </p>
      </Card>
    </div>
  );
}

function ExternalLink({ href, children }: { href: string; children: React.ReactNode }) {
  return (
    <a
      className="text-accent-600 underline hover:text-accent-500 dark:text-accent-400"
      href={href}
      target="_blank"
      rel="noreferrer"
    >
      {children}
    </a>
  );
}

/** App version from Tauri; `null` outside a Tauri context (tests, plain web). */
function useAppVersion(): string | null {
  const [version, setVersion] = useState<string | null>(null);

  useEffect(() => {
    void import("@tauri-apps/api/app")
      .then(({ getVersion }) => getVersion())
      .then(setVersion)
      .catch(() => undefined);
  }, []);

  return version;
}
