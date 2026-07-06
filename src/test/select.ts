import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

/** Opens a custom Select by its accessible name and picks an option. */
export async function chooseOption(selectLabel: string, optionLabel: string): Promise<void> {
  await userEvent.click(screen.getByRole("button", { name: selectLabel }));
  await userEvent.click(screen.getByRole("option", { name: optionLabel }));
}
