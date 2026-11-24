import { screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import type { Backup, WorldRow } from "@/lib/saves";
import { renderWith } from "@/test/render";
import { RestoreBackupDialog, type Restoring } from "./RestoreBackupDialog";

const WORLD = { folder: "factory", name: "The Works" } as WorldRow;

const BACKUP: Backup = {
  file: "2026-11-21_factory.zip",
  folder: "factory",
  name: "The Factory",
  madeAt: 1_795_000_000,
  bytes: 4_096,
  automatic: false,
};

function renderDialog(restoring: Partial<Restoring> = {}) {
  const onClose = vi.fn();
  const onRestore = vi.fn();
  const rendered = renderWith(
    <RestoreBackupDialog
      restoring={{
        backup: BACKUP,
        label: "Today at 14:02",
        world: WORLD,
        ...restoring,
      }}
      onClose={onClose}
      onRestore={onRestore}
    />,
  );
  return { ...rendered, onClose, onRestore };
}

test("names the backup as it was called then and the world as it is called now", () => {
  renderDialog();

  expect(screen.getByText("Restore The Factory?")).toBeTruthy();
  expect(
    screen.getByText(
      "The backup is from today at 14:02. As a copy it becomes a world of its own next to The Works. Replace puts it in place of The Works, which goes to the recycle bin as it is now.",
    ),
  ).toBeTruthy();
});

test("restores next to the world or in place of it, as the player picks", async () => {
  const copied = renderDialog();
  await copied.user.click(
    screen.getByRole("button", { name: "Restore as a copy" }),
  );
  expect(copied.onRestore).toHaveBeenCalledWith(BACKUP.file, "copy");
  expect(copied.onClose).toHaveBeenCalledTimes(1);
  copied.unmount();

  const replaced = renderDialog();
  await replaced.user.click(screen.getByRole("button", { name: "Replace" }));
  expect(replaced.onRestore).toHaveBeenCalledWith(BACKUP.file, "replace");
});

test("offers only a restore when the world of the backup is gone", async () => {
  const { user, onRestore } = renderDialog({
    world: null,
    label: "20 November 2026",
  });

  expect(
    screen.getByText(
      "The backup is from 20 November 2026. It comes back as a world of its own.",
    ),
  ).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Replace" })).toBeNull();

  await user.click(screen.getByRole("button", { name: "Restore" }));

  expect(onRestore).toHaveBeenCalledWith(BACKUP.file, "copy");
});

test("falls back to the folder for a backup that kept no name", () => {
  renderDialog({ backup: { ...BACKUP, name: null } });

  expect(screen.getByText("Restore factory?")).toBeTruthy();
});

test("restores nothing when the player cancels", async () => {
  const { user, onRestore, onClose } = renderDialog();

  await user.click(screen.getByRole("button", { name: "Cancel" }));

  expect(onRestore).not.toHaveBeenCalled();
  expect(onClose).toHaveBeenCalledTimes(1);
});
