import { fireEvent, render, screen } from "@testing-library/react";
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
