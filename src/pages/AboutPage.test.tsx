import { render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { AboutPage } from "./AboutPage";

vi.mock("@tauri-apps/api/app", () => ({
  getVersion: () => Promise.resolve("1.2.3"),
}));

describe("AboutPage", () => {
  it("shows the app name and version", async () => {
    render(<AboutPage />);
    expect(screen.getByRole("heading", { name: "Framework Fan Control" })).toBeInTheDocument();
    expect(await screen.findByText("Version 1.2.3")).toBeInTheDocument();
  });

  it("links to the project and upstream fw-fanctrl", () => {
    render(<AboutPage />);
    expect(screen.getByRole("link", { name: "Project homepage" })).toHaveAttribute(
      "href",
      "https://github.com/jslay88/fw-fanctrl-gui",
    );
    expect(screen.getByRole("link", { name: "Report an issue" })).toHaveAttribute(
      "href",
      "https://github.com/jslay88/fw-fanctrl-gui/issues",
    );
    expect(screen.getByRole("link", { name: /fw-fanctrl \(the service/ })).toHaveAttribute(
      "href",
      "https://github.com/TamtamHero/fw-fanctrl",
    );
  });

  it("mentions the MIT license", () => {
    render(<AboutPage />);
    expect(screen.getByText(/MIT License/)).toBeInTheDocument();
  });
});
