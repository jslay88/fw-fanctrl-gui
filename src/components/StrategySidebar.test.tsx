import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { StrategySidebar } from "./StrategySidebar";
import { sampleConfig } from "../test/fixtures";
import type { FanctrlConfig } from "../lib/types";

function setup(config = sampleConfig(), selected = "medium") {
  const onChange = vi.fn();
  const onSelect = vi.fn();
  const onError = vi.fn();
  render(
    <StrategySidebar
      config={config}
      selected={selected}
      onSelect={onSelect}
      onChange={onChange}
      onError={onError}
    />,
  );
  return { onChange, onSelect, onError };
}

describe("StrategySidebar", () => {
  it("lists strategies and marks the default", () => {
    setup();
    expect(screen.getByRole("button", { name: /quiet/ })).toBeInTheDocument();
    expect(screen.getByTitle("Default strategy")).toBeInTheDocument();
  });

  it("selects a strategy on click", async () => {
    const { onSelect } = setup();
    await userEvent.click(screen.getByRole("button", { name: /quiet/ }));
    expect(onSelect).toHaveBeenCalledWith("quiet");
  });

  it("creates a new strategy with a unique name", async () => {
    const { onChange } = setup();
    await userEvent.click(screen.getByRole("button", { name: "New" }));
    const [config, selected] = onChange.mock.calls[0] as [FanctrlConfig, string];
    expect(selected).toBe("new-strategy");
    expect(config.strategies["new-strategy"]).toBeDefined();
  });

  it("duplicates the selected strategy", async () => {
    const { onChange } = setup();
    await userEvent.click(screen.getByRole("button", { name: "Duplicate" }));
    const [config, selected] = onChange.mock.calls[0] as [FanctrlConfig, string];
    expect(selected).toBe("medium-copy");
    expect(config.strategies["medium-copy"]).toEqual(config.strategies.medium);
  });

  it("deletes an unreferenced strategy and reselects", async () => {
    const { onChange } = setup();
    await userEvent.click(screen.getByRole("button", { name: "Delete" }));
    const [config, selected] = onChange.mock.calls[0] as [FanctrlConfig, string];
    expect(Object.keys(config.strategies)).toEqual(["quiet"]);
    expect(selected).toBe("quiet");
  });

  it("reports an error when deleting the default strategy", async () => {
    const { onChange, onError } = setup(sampleConfig(), "quiet");
    await userEvent.click(screen.getByRole("button", { name: "Delete" }));
    expect(onChange).not.toHaveBeenCalled();
    expect(onError).toHaveBeenCalledWith(expect.stringContaining("default strategy"));
  });

  it("renames via the rename button and input", async () => {
    const { onChange } = setup();
    await userEvent.click(screen.getByRole("button", { name: "Rename" }));
    const input = screen.getByLabelText("Rename strategy");
    await userEvent.clear(input);
    await userEvent.type(input, "balanced{Enter}");
    const [config, selected] = onChange.mock.calls[0] as [FanctrlConfig, string];
    expect(selected).toBe("balanced");
    expect(config.strategies.balanced).toBeDefined();
    expect(config.strategies.medium).toBeUndefined();
  });

  it("sets default and battery strategies", async () => {
    const { onChange } = setup();
    await userEvent.click(screen.getByRole("button", { name: "Set as default" }));
    expect((onChange.mock.calls[0][0] as FanctrlConfig).defaultStrategy).toBe("medium");

    await userEvent.click(screen.getByRole("button", { name: "Set for battery" }));
    expect((onChange.mock.calls[1][0] as FanctrlConfig).strategyOnDischarging).toBe("medium");
  });
});
