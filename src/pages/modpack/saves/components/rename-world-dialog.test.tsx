import { screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import type { WorldRow } from "@/lib/saves";
import { renderWith } from "@/test/render";
import { RenameWorldDialog } from "./rename-world-dialog";

const WORLD = { folder: "factory", name: "The Factory" } as WorldRow;

function renderDialog(world: WorldRow | null = WORLD) {
  const onClose = vi.fn();
  const onRename = vi.fn();
  const dialog = (shown: WorldRow | null) => (
    <RenameWorldDialog world={shown} onClose={onClose} onRename={onRename} />
  );
  const rendered = renderWith(dialog(world));
  return {
    ...rendered,
    onClose,
    onRename,
    show: (shown: WorldRow | null) => rendered.rerender(dialog(shown)),
  };
}

function nameField(): HTMLInputElement {
  return screen.getByRole("textbox", { name: "World name" });
}

function renameButton(): HTMLButtonElement {
  return screen.getByRole("button", { name: "Rename" });
}

test("starts on the world's name and says which folder stays", () => {
  renderDialog();

  expect(nameField().value).toBe("The Factory");
  expect(screen.getByText(/The folder stays factory\./)).toBeTruthy();
  expect(screen.getByText("11 of 32 characters")).toBeTruthy();
  expect(renameButton().disabled).toBe(true);
});

test("renames to the trimmed name on Enter and closes", async () => {
  const { user, onRename, onClose } = renderDialog();

  await user.clear(nameField());
  await user.type(nameField(), "  Works  {Enter}");

  expect(onRename).toHaveBeenCalledWith("factory", "Works");
  expect(onClose).toHaveBeenCalledTimes(1);
});

test("renames through the button", async () => {
  const { user, onRename } = renderDialog();

  await user.type(nameField(), " 2");
  await user.click(renameButton());

  expect(onRename).toHaveBeenCalledWith("factory", "The Factory 2");
});

test("refuses an empty name, the same name and one over 32 characters", async () => {
  const { user, onRename } = renderDialog();

  await user.clear(nameField());
  await user.type(nameField(), "   {Enter}");
  expect(renameButton().disabled).toBe(true);

  await user.type(nameField(), "The Factory {Enter}");
  expect(renameButton().disabled).toBe(true);

  await user.clear(nameField());
  await user.type(nameField(), `${"a".repeat(33)}{Enter}`);
  expect(screen.getByText("33 of 32 characters")).toBeTruthy();
  expect(renameButton().disabled).toBe(true);
  expect(onRename).not.toHaveBeenCalled();

  await user.type(nameField(), "{Backspace}");
  expect(renameButton().disabled).toBe(false);
});

test("forgets a name that was typed and then cancelled", async () => {
  const { user, onClose, onRename, show } = renderDialog();

  await user.type(nameField(), " draft");
  await user.click(screen.getByRole("button", { name: "Cancel" }));
  expect(onClose).toHaveBeenCalledTimes(1);
  expect(onRename).not.toHaveBeenCalled();

  show(null);
  expect(screen.queryByRole("alertdialog")).toBeNull();
  show(WORLD);

  expect(nameField().value).toBe("The Factory");
});
