import { useState } from "react";
import { screen, within } from "@testing-library/react";
import { afterEach, describe, expect, test, vi } from "vitest";
import { renderWith } from "@/test/render";
import { ConfirmDialog } from "./confirm-dialog";

interface AskingProps {
  cancelLabel?: string;
  onConfirm?: (world: string | null) => void;
  onClose?: () => void;
}

function Asking({ cancelLabel, onConfirm, onClose }: AskingProps) {
  const [world, setWorld] = useState<string | null>("Skyblock");

  return (
    <ConfirmDialog
      open={world !== null}
      title={`Delete ${world}?`}
      description={world && `${world} goes to the recycle bin.`}
      confirmLabel="Delete"
      cancelLabel={cancelLabel}
      tone="destructive"
      onClose={() => {
        onClose?.();
        setWorld(null);
      }}
      onConfirm={() => onConfirm?.(world)}
    >
      {world && <p>It has no backup.</p>}
    </ConfirmDialog>
  );
}

function closingSlowly() {
  const styleOf = window.getComputedStyle.bind(window);
  vi.spyOn(window, "getComputedStyle").mockImplementation((element, pseudo) => {
    const style = styleOf(element, pseudo);
    Object.defineProperty(style, "animationName", {
      configurable: true,
      get: () => (element.getAttribute("data-state") === "closed" ? "out" : ""),
    });
    return style;
  });
}

afterEach(() => {
  vi.restoreAllMocks();
});

describe("ConfirmDialog", () => {
  test("asks with its title, its description and what it was given to show", () => {
    renderWith(<Asking />);

    const alert = screen.getByRole("alertdialog", { name: "Delete Skyblock?" });
    expect(
      within(alert).getByText("Skyblock goes to the recycle bin."),
    ).toBeTruthy();
    expect(within(alert).getByText("It has no backup.")).toBeTruthy();
    expect(within(alert).getByRole("button", { name: "Cancel" })).toBeTruthy();
  });

  test("confirms once and closes", async () => {
    const onConfirm = vi.fn();
    const onClose = vi.fn();
    const { user } = renderWith(
      <Asking onConfirm={onConfirm} onClose={onClose} />,
    );

    await user.click(screen.getByRole("button", { name: "Delete" }));

    expect(onConfirm).toHaveBeenCalledExactlyOnceWith("Skyblock");
    expect(onClose).toHaveBeenCalledOnce();
    expect(screen.queryByRole("alertdialog")).toBeNull();
  });

  test("closes without confirming on its other button, under the name it was given", async () => {
    const onConfirm = vi.fn();
    const onClose = vi.fn();
    const { user } = renderWith(
      <Asking
        cancelLabel="Keep the world"
        onConfirm={onConfirm}
        onClose={onClose}
      />,
    );

    await user.click(screen.getByRole("button", { name: "Keep the world" }));

    expect(onConfirm).not.toHaveBeenCalled();
    expect(onClose).toHaveBeenCalledOnce();
    expect(screen.queryByRole("alertdialog")).toBeNull();
  });

  test("closes without confirming on Escape", async () => {
    const onConfirm = vi.fn();
    const onClose = vi.fn();
    const { user } = renderWith(
      <Asking onConfirm={onConfirm} onClose={onClose} />,
    );

    await user.keyboard("{Escape}");

    expect(onConfirm).not.toHaveBeenCalled();
    expect(onClose).toHaveBeenCalledOnce();
  });

  test("still says what it asked about while it closes", async () => {
    closingSlowly();
    const { user } = renderWith(<Asking />);

    await user.click(screen.getByRole("button", { name: "Delete" }));

    const alert = screen.getByRole("alertdialog", { hidden: true });
    expect(alert.getAttribute("data-state")).toBe("closed");
    expect(within(alert).getByText("Delete Skyblock?")).toBeTruthy();
    expect(
      within(alert).getByText("Skyblock goes to the recycle bin."),
    ).toBeTruthy();
    expect(within(alert).getByText("It has no backup.")).toBeTruthy();
  });
});
