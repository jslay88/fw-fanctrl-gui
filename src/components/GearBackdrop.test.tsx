import { render } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { GearBackdrop } from "./GearBackdrop";

describe("GearBackdrop", () => {
  it("renders a decorative gear hidden from assistive tech", () => {
    const { getByTestId } = render(<GearBackdrop />);
    const svg = getByTestId("gear-backdrop");
    expect(svg).toHaveAttribute("aria-hidden", "true");
    expect(svg.querySelector("path")).not.toBeNull();
  });
});
