import { render } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { useTheme } from "./useTheme";
import type { ThemePreference } from "../lib/settings";

let systemDark = false;
let changeListener: ((event: { matches: boolean }) => void) | null = null;

function Probe({ preference }: { preference: ThemePreference }) {
  const resolved = useTheme(preference);
  return <span data-testid="resolved">{resolved}</span>;
}

describe("useTheme", () => {
  beforeEach(() => {
    systemDark = false;
    changeListener = null;
    document.documentElement.classList.remove("dark");
    vi.stubGlobal("matchMedia", (query: string) => ({
      matches: systemDark,
      media: query,
      addEventListener: (_: string, listener: (event: { matches: boolean }) => void) => {
        changeListener = listener;
      },
      removeEventListener: () => {
        changeListener = null;
      },
    }));
  });

  it("applies an explicit dark preference", () => {
    const { getByTestId } = render(<Probe preference="dark" />);
    expect(getByTestId("resolved")).toHaveTextContent("dark");
    expect(document.documentElement.classList.contains("dark")).toBe(true);
  });

  it("applies an explicit light preference", () => {
    document.documentElement.classList.add("dark");
    const { getByTestId } = render(<Probe preference="light" />);
    expect(getByTestId("resolved")).toHaveTextContent("light");
    expect(document.documentElement.classList.contains("dark")).toBe(false);
  });

  it("follows the system preference", () => {
    systemDark = true;
    const { getByTestId } = render(<Probe preference="system" />);
    expect(getByTestId("resolved")).toHaveTextContent("dark");
  });

  it("reacts to live system theme changes", async () => {
    const { getByTestId } = render(<Probe preference="system" />);
    expect(getByTestId("resolved")).toHaveTextContent("light");

    const { act } = await import("@testing-library/react");
    act(() => {
      changeListener?.({ matches: true });
    });
    expect(getByTestId("resolved")).toHaveTextContent("dark");
    expect(document.documentElement.classList.contains("dark")).toBe(true);
  });
});
