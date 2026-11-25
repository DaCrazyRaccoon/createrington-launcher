import { screen } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import { renderWith } from "@/test/render";
import { StopGameDialog, type StopTarget } from "./StopGameDialog";

const RUNNING: StopTarget = { id: "cogs", name: "Cogs & Steam" };

function renderDialog(target: StopTarget | null) {
  const onConfirm = vi.fn();
  const onClose = vi.fn();
  const rendered = renderWith(
    <StopGameDialog target={target} onClose={onClose} onConfirm={onConfirm} />,
  );
  return { ...rendered, onConfirm, onClose };
}

describe("StopGameDialog", () => {
  test("asks about the instance by name and warns what is lost", () => {
    renderDialog(RUNNING);

    const alert = screen.getByRole("alertdialog", {
      name: "Stop Cogs & Steam?",
    });
    expect(alert.textContent).toContain(
      "Anything not saved since the last autosave is lost.",
    );
  });

  test("stops the instance it asked about and closes", async () => {
    const { user, onConfirm, onClose } = renderDialog(RUNNING);

    await user.click(screen.getByRole("button", { name: "Stop" }));

    expect(onConfirm).toHaveBeenCalledExactlyOnceWith("cogs");
    expect(onClose).toHaveBeenCalledOnce();
  });

  test("leaves the game running on Cancel", async () => {
    const { user, onConfirm, onClose } = renderDialog(RUNNING);

    await user.click(screen.getByRole("button", { name: "Cancel" }));

    expect(onConfirm).not.toHaveBeenCalled();
    expect(onClose).toHaveBeenCalledOnce();
  });

  test("is not there without a game to stop", () => {
    renderDialog(null);

    expect(screen.queryByRole("alertdialog")).toBeNull();
  });
});
