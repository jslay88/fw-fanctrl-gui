import { useEffect, useState } from "react";
import type { ThemePreference } from "../lib/settings";

const DARK_QUERY = "(prefers-color-scheme: dark)";

/**
 * Applies the resolved theme by toggling the `dark` class on <html>.
 * "system" follows the OS live via `prefers-color-scheme`, which the Tauri
 * webview keeps in sync with the desktop color scheme.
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

  const resolved = preference === "system" ? (systemDark ? "dark" : "light") : preference;

  useEffect(() => {
    document.documentElement.classList.toggle("dark", resolved === "dark");
  }, [resolved]);

  return resolved;
}
