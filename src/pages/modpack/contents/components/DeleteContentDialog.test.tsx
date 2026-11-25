import { screen, within } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { ContentRow } from "@/lib/contents";
import type { Deletion } from "@/pages/modpack/contents/hooks/use-content-actions";
import { renderWith } from "@/test/render";
import { DeleteContentDialog } from "./DeleteContentDialog";

function modNamed(title: string, name: string): ContentRow {
  return {
    title,
    name,
    path: `mods/${name}`,
    folder: "mods",
    origin: {
      origin: "added",
      addedAt: 0,
      source: "modrinth",
      projectId: title,
      versionId: "1",
    },
  } as ContentRow;
}

const FABRIC_API = modNamed("Fabric API", "fabric-api-0.100.jar");
const SODIUM = modNamed("Sodium", "sodium-0.6.0.jar");
const INDIUM = modNamed("Indium", "indium-1.0.jar");
const LISTED = [FABRIC_API, SODIUM, INDIUM];

function renderDialog(deletion: Partial<Deletion> = {}) {
  const onToggle = vi.fn();
  const onCancel = vi.fn();
  const onConfirm = vi.fn();
  const rendered = renderWith(
    <DeleteContentDialog
      deletion={{
        item: FABRIC_API,
        plan: { neededBy: [], onlyNeeded: [] },
        chosen: new Set(),
        ...deletion,
      }}
      itemAt={(path) => LISTED.find((item) => item.path === path)}
      onToggle={onToggle}
      onCancel={onCancel}
      onConfirm={onConfirm}
    />,
  );
  return { ...rendered, onToggle, onCancel, onConfirm };
}

function alert(): HTMLElement {
  return screen.getByRole("alertdialog");
}

describe("DeleteContentDialog", () => {
  test("asks about the file by its project and its file name", async () => {
    const { user, onConfirm } = renderDialog();

    expect(within(alert()).getByText("Delete Fabric API?")).toBeTruthy();
    expect(
      within(alert()).getByText(
        "Are you sure you want to delete fabric-api-0.100.jar?",
      ),
    ).toBeTruthy();
    expect(within(alert()).queryByText(/may stop working/)).toBeNull();
    expect(within(alert()).queryByRole("checkbox")).toBeNull();

    await user.click(within(alert()).getByRole("button", { name: "Delete" }));

    expect(onConfirm).toHaveBeenCalledTimes(1);
  });

  test("names what needs the file, by project where the list knows it", () => {
    renderDialog({
      plan: {
        neededBy: [SODIUM.path, "mods/unlisted-1.2.jar"],
        onlyNeeded: [],
      },
    });

    expect(
      within(alert()).getByText("Sodium and unlisted-1.2.jar"),
    ).toBeTruthy();
    expect(
      within(alert()).getByText(/require it and may stop working without it\./),
    ).toBeTruthy();
  });

  test("says requires for a single file that needs it", () => {
    renderDialog({ plan: { neededBy: [SODIUM.path], onlyNeeded: [] } });

    expect(
      within(alert()).getByText(
        /requires it and may stop working without it\./,
      ),
    ).toBeTruthy();
  });

  test("names three and counts the rest when more than four need the file", () => {
    renderDialog({
      plan: {
        neededBy: [
          SODIUM.path,
          INDIUM.path,
          "mods/c.jar",
          "mods/d.jar",
          "mods/e.jar",
        ],
        onlyNeeded: [],
      },
    });

    expect(
      within(alert()).getByText("Sodium, Indium, c.jar and 2 more"),
    ).toBeTruthy();
  });

  test("offers what only this file needed, ticked as the player chose", async () => {
    const { user, onToggle } = renderDialog({
      item: SODIUM,
      plan: { neededBy: [], onlyNeeded: [INDIUM.path, FABRIC_API.path] },
      chosen: new Set([INDIUM.path]),
    });

    expect(
      within(alert()).getByText("Only Sodium needed these. Delete them too?"),
    ).toBeTruthy();
    const boxes = within(alert()).getAllByRole("checkbox");
    expect(boxes.map((box) => box.getAttribute("aria-checked"))).toEqual([
      "true",
      "false",
    ]);
    expect(within(alert()).getByText("indium-1.0.jar")).toBeTruthy();

    await user.click(within(alert()).getByText("Fabric API"));

    expect(onToggle).toHaveBeenCalledWith(FABRIC_API.path);
  });

  test("asks about one file that only this one needed in the singular", () => {
    renderDialog({
      item: SODIUM,
      plan: { neededBy: [], onlyNeeded: [INDIUM.path] },
    });

    expect(
      within(alert()).getByText("Only Sodium needed this. Delete it too?"),
    ).toBeTruthy();
  });

  test("deletes nothing when the player cancels", async () => {
    const { user, onConfirm, onCancel } = renderDialog();

    await user.click(within(alert()).getByRole("button", { name: "Cancel" }));

    expect(onConfirm).not.toHaveBeenCalled();
    expect(onCancel).toHaveBeenCalledTimes(1);
  });
});
