import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { Select } from "./Select";

const OPTIONS = [
  { value: "a", label: "Alpha" },
  { value: "b", label: "Beta" },
  { value: "c", label: "Gamma" },
];

function setup(onChange = vi.fn(), disabled = false) {
  render(
    <Select ariaLabel="Pick" value="b" options={OPTIONS} onChange={onChange} disabled={disabled} />,
  );
  return onChange;
}

describe("Select", () => {
  it("shows the selected label and opens on click", async () => {
    setup();
    const trigger = screen.getByRole("button", { name: "Pick" });
    expect(trigger).toHaveTextContent("Beta");
    expect(screen.queryByRole("listbox")).not.toBeInTheDocument();

    await userEvent.click(trigger);
    expect(screen.getByRole("listbox")).toBeInTheDocument();
    expect(screen.getByRole("option", { name: "Beta" })).toHaveAttribute("aria-selected", "true");
  });

  it("picks an option with the mouse", async () => {
    const onChange = setup();
    await userEvent.click(screen.getByRole("button", { name: "Pick" }));
    await userEvent.click(screen.getByRole("option", { name: "Gamma" }));
    expect(onChange).toHaveBeenCalledWith("c");
    expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
  });

  it("navigates and picks with the keyboard", async () => {
    const onChange = setup();
    const trigger = screen.getByRole("button", { name: "Pick" });
    trigger.focus();

    await userEvent.keyboard("{ArrowDown}"); // opens, highlight on Beta
    expect(screen.getByRole("listbox")).toBeInTheDocument();
    await userEvent.keyboard("{ArrowDown}{Enter}"); // highlight Gamma, pick
    expect(onChange).toHaveBeenCalledWith("c");
  });

  it("closes on Escape and on outside clicks without changing the value", async () => {
    const onChange = setup();
    const trigger = screen.getByRole("button", { name: "Pick" });

    await userEvent.click(trigger);
    await userEvent.keyboard("{Escape}");
    expect(screen.queryByRole("listbox")).not.toBeInTheDocument();

    await userEvent.click(trigger);
    await userEvent.click(document.body);
    expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
    expect(onChange).not.toHaveBeenCalled();
  });

  it("portals the list to the body so cards cannot cover it", async () => {
    setup();
    await userEvent.click(screen.getByRole("button", { name: "Pick" }));
    expect(screen.getByRole("listbox").parentElement).toBe(document.body);
  });

  it("closes when the page scrolls under the list", async () => {
    setup();
    await userEvent.click(screen.getByRole("button", { name: "Pick" }));
    expect(screen.getByRole("listbox")).toBeInTheDocument();

    window.dispatchEvent(new Event("scroll"));
    await waitFor(() => {
      expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
    });
  });

  it("does not open when disabled", async () => {
    setup(vi.fn(), true);
    const trigger = screen.getByRole("button", { name: "Pick" });
    expect(trigger).toBeDisabled();
    await userEvent.click(trigger);
    expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
  });
});
