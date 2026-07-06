import { useEffect, useState } from "react";
import type { ThemePreference } from "../lib/settings";

const DARK_QUERY = "(prefers-color-scheme: dark)";

/**
 * Applies the resolved theme by toggling the `dark` class on <html>.
 *
 * "system" primarily follows Tauri's native window theme (reliable on every
 * desktop), with the `prefers-color-scheme` media query as initial value and
 * fallback for non-Tauri contexts such as tests.
 */
export function useTheme(preference: ThemePreference): "light" | "dark" {
  const [systemDark, setSystemDark] = useState(() => window.matchMedia(DARK_QUERY).matches);

  useEffect(() => {
    const query = window.matchMedia(DARK_QUERY);
    const onChange = (event: MediaQueryListEvent) => {
      setSystemDark(event.matches);
    };
    query.addEventListener("change", onChange);
    return () => {
      query.removeEventListener("change", onChange);
    };
  }, []);

  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | undefined;

    void import("@tauri-apps/api/window")
      .then(async ({ getCurrentWindow }) => {
        const currentWindow = getCurrentWindow();
        const theme = await currentWindow.theme();
        if (!cancelled && theme !== null) setSystemDark(theme === "dark");

        const fn = await currentWindow.onThemeChanged(({ payload }) => {
          setSystemDark(payload === "dark");
        });
        if (cancelled) fn();
        else unlisten = fn;
      })
      .catch(() => undefined);

    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);

  const resolved = preference === "system" ? (systemDark ? "dark" : "light") : preference;

  useEffect(() => {
    document.documentElement.classList.toggle("dark", resolved === "dark");
  }, [resolved]);

  return resolved;
}
