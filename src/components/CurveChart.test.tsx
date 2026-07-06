import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { CurveChart } from "./CurveChart";
import { VIEW_HEIGHT, VIEW_WIDTH, speedToY, tempToX } from "./chart";
import type { CurvePoint } from "../lib/types";

const curve: CurvePoint[] = [
  { temp: 0, speed: 0 },
  { temp: 60, speed: 20 },
  { temp: 85, speed: 100 },
];

/** Makes the SVG report a 1:1 mapping between client and viewBox coords. */
function mockChartRect() {
  const svg = screen.getByRole("img", { name: /fan curve editor/i });
  svg.getBoundingClientRect = () => ({
    left: 0,
    top: 0,
    width: VIEW_WIDTH,
    height: VIEW_HEIGHT,
    right: VIEW_WIDTH,
    bottom: VIEW_HEIGHT,
    x: 0,
    y: 0,
    toJSON: () => ({}),
  });
  return svg;
}

describe("CurveChart", () => {
  it("renders a handle per point and the live marker", () => {
    render(<CurveChart curve={curve} onChange={vi.fn()} liveTemp={54} />);
    expect(screen.getByTestId("curve-point-0")).toBeInTheDocument();
    expect(screen.getByTestId("curve-point-2")).toBeInTheDocument();
    expect(screen.getByTestId("live-marker")).toBeInTheDocument();
  });

  it("omits the live marker without a live temperature", () => {
    render(<CurveChart curve={curve} onChange={vi.fn()} />);
    expect(screen.queryByTestId("live-marker")).not.toBeInTheDocument();
  });

  it("drags a point and reports the moved curve", () => {
    const onChange = vi.fn();
    render(<CurveChart curve={curve} onChange={onChange} />);
    const svg = mockChartRect();

    fireEvent.pointerDown(screen.getByTestId("curve-point-1"), { pointerId: 1 });
    fireEvent.pointerMove(svg, {
      clientX: tempToX(70),
      clientY: speedToY(40),
    });

    expect(onChange).toHaveBeenCalledWith([
      { temp: 0, speed: 0 },
      { temp: 70, speed: 40 },
      { temp: 85, speed: 100 },
    ]);
  });

  it("stops reporting after the drag ends", () => {
    const onChange = vi.fn();
    render(<CurveChart curve={curve} onChange={onChange} />);
    const svg = mockChartRect();

    fireEvent.pointerDown(screen.getByTestId("curve-point-1"), { pointerId: 1 });
    fireEvent.pointerUp(svg);
    fireEvent.pointerMove(svg, { clientX: tempToX(70), clientY: speedToY(40) });

    expect(onChange).not.toHaveBeenCalled();
  });

  it("adds a point on double-clicking the plot", () => {
    const onChange = vi.fn();
    render(<CurveChart curve={curve} onChange={onChange} />);
    const svg = mockChartRect();

    fireEvent.doubleClick(svg, { clientX: tempToX(30), clientY: speedToY(10) });

    const next = onChange.mock.calls[0][0] as CurvePoint[];
    expect(next).toHaveLength(4);
    expect(next.map((p) => p.temp)).toContain(30);
  });

  it("removes a point on double-clicking it", () => {
    const onChange = vi.fn();
    render(<CurveChart curve={curve} onChange={onChange} />);
    mockChartRect();

    fireEvent.doubleClick(screen.getByTestId("curve-point-1"));

    expect(onChange).toHaveBeenCalledWith([
      { temp: 0, speed: 0 },
      { temp: 85, speed: 100 },
    ]);
  });

  it("edits a point precisely via the context menu", async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<CurveChart curve={curve} onChange={onChange} />);

    fireEvent.contextMenu(screen.getByTestId("curve-point-1"));
    const dialog = screen.getByRole("dialog", { name: /edit curve point/i });
    expect(dialog).toBeInTheDocument();

    const tempInput = screen.getByLabelText("Point temperature");
    const speedInput = screen.getByLabelText("Point speed");
    expect(tempInput).toHaveValue(60);
    expect(speedInput).toHaveValue(20);

    await user.clear(tempInput);
    await user.type(tempInput, "95");
    await user.clear(speedInput);
    await user.type(speedInput, "90");
    await user.click(screen.getByRole("button", { name: "Set" }));

    // Temp 95 crosses the 85° point, so the curve reorders.
    expect(onChange).toHaveBeenCalledWith([
      { temp: 0, speed: 0 },
      { temp: 85, speed: 100 },
      { temp: 95, speed: 90 },
    ]);
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("deletes a point via the context menu", async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<CurveChart curve={curve} onChange={onChange} />);

    fireEvent.contextMenu(screen.getByTestId("curve-point-1"));
    await user.click(screen.getByRole("button", { name: "Delete" }));

    expect(onChange).toHaveBeenCalledWith([
      { temp: 0, speed: 0 },
      { temp: 85, speed: 100 },
    ]);
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("keeps the context menu inside the chart near the edges", () => {
    render(<CurveChart curve={curve} onChange={vi.fn()} />);
    const svg = mockChartRect();
    const wrapper = svg.parentElement as HTMLElement;
    wrapper.getBoundingClientRect = svg.getBoundingClientRect;

    fireEvent.contextMenu(screen.getByTestId("curve-point-2"), {
      clientX: VIEW_WIDTH - 4,
      clientY: VIEW_HEIGHT - 4,
    });

    const dialog = screen.getByRole("dialog", { name: /edit curve point/i });
    const left = Number.parseFloat(dialog.style.left);
    const top = Number.parseFloat(dialog.style.top);
    expect(left).toBeLessThanOrEqual(VIEW_WIDTH - 178);
    expect(top).toBeLessThanOrEqual(VIEW_HEIGHT - 134);
    expect(left).toBeGreaterThanOrEqual(0);
    expect(top).toBeGreaterThanOrEqual(0);
  });

  it("disables delete for the last remaining point", () => {
    render(<CurveChart curve={[{ temp: 50, speed: 50 }]} onChange={vi.fn()} />);
    fireEvent.contextMenu(screen.getByTestId("curve-point-0"));
    expect(screen.getByRole("button", { name: "Delete" })).toBeDisabled();
  });

  it("closes the context menu on Escape without changes", () => {
    const onChange = vi.fn();
    render(<CurveChart curve={curve} onChange={onChange} />);

    fireEvent.contextMenu(screen.getByTestId("curve-point-1"));
    fireEvent.keyDown(document, { key: "Escape" });

    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(onChange).not.toHaveBeenCalled();
  });

  it("does not open the context menu when disabled", () => {
    render(<CurveChart curve={curve} onChange={vi.fn()} disabled />);
    fireEvent.contextMenu(screen.getByTestId("curve-point-1"));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("ignores interactions when disabled", () => {
    const onChange = vi.fn();
    render(<CurveChart curve={curve} onChange={onChange} disabled />);
    const svg = mockChartRect();

    fireEvent.pointerDown(screen.getByTestId("curve-point-1"), { pointerId: 1 });
    fireEvent.pointerMove(svg, { clientX: tempToX(70), clientY: speedToY(40) });
    fireEvent.doubleClick(svg, { clientX: tempToX(30), clientY: speedToY(10) });

    expect(onChange).not.toHaveBeenCalled();
  });
});
