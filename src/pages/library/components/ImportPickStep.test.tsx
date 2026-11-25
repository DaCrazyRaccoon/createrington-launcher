import { Dialog } from "@createrington/ui";
import { screen } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { FoundInstance, ImportHolding } from "@/lib/importing";
import { DialogContent } from "@/components/ui/dialog";
import type { Importing } from "@/pages/library/hooks/use-import";
import { renderWith } from "@/test/render";
import { ImportPickStep } from "./ImportPickStep";

const LINKED: FoundInstance = {
  launcher: "modrinth",
  name: "Cogs & Steam",
  folder: "C:/ModrinthApp/profiles/Cogs & Steam",
  minecraftVersion: "1.21.1",
  loader: "neoforge-21.1.222",
  pack: {
    site: "modrinth",
    projectId: "cogs",
    versionId: "v9",
    name: "Cogs & Steam",
    version: "2.1.0",
  },
  existing: [],
  installs: true,
  lastPlayed: null,
  worlds: 1,
  memoryMb: null,
  iconUrl: null,
};

const UNLINKED: FoundInstance = { ...LINKED, pack: null, installs: false };

const WORLDS: ImportHolding = {
  kind: "worlds",
  entries: ["saves"],
  count: 1,
  memoryMb: null,
  second: 0,
  off: 0,
  names: ["New World"],
};

const HERE = { id: "here", name: "Cogs & Steam", folder: "Cogs & Steam" };
const COPY = { id: "copy", name: "Cogs & Steam", folder: "Cogs & Steam (2)" };

function renderStep(found: FoundInstance, ticked: boolean) {
  const start = vi.fn();
  const importing = {
    picked: found,
    holdings: [WORLDS],
    sizes: [{ kind: "worlds", bytes: 4_900_000_000 }],
    ticked: new Set(ticked ? ["worlds"] : []),
    starting: false,
    failure: null,
    back: () => undefined,
    toggle: () => undefined,
    start,
    dismissFailure: () => undefined,
  } as unknown as Importing;
  const rendered = renderWith(
    <Dialog open>
      <DialogContent>
        <ImportPickStep
          found={found}
          importing={importing}
          onClose={() => undefined}
        />
      </DialogContent>
    </Dialog>,
  );
  return { ...rendered, start };
}

describe("ImportPickStep", () => {
  test("says the modpack of a site is installed before the copy", () => {
    renderStep(LINKED, true);

    expect(
      screen.getByText("Installs the modpack, then copies 4.9 GB"),
    ).toBeTruthy();
    expect(
      screen.getByText(
        /installs Cogs & Steam 2\.1\.0 from Modrinth as a new instance/,
      ),
    ).toBeTruthy();
  });

  test("names no modpack for an instance without a linked one", () => {
    renderStep(UNLINKED, true);

    expect(screen.getByText("Copies 4.9 GB")).toBeTruthy();
    expect(screen.queryByText(/Installs the modpack/)).toBeNull();
  });

  test("has nothing to copy for an unlinked instance with nothing ticked", () => {
    renderStep(UNLINKED, false);

    expect(screen.getByText("Nothing to copy")).toBeTruthy();
  });

  test("starts at once when the launcher has no instance of the modpack", async () => {
    const { user, start } = renderStep(LINKED, true);

    await user.click(screen.getByRole("button", { name: "Import" }));

    expect(start).toHaveBeenCalledExactlyOnceWith(null);
    expect(screen.queryByRole("alertdialog")).toBeNull();
  });

  test("asks before it starts when the launcher has the modpack, and makes a copy on New copy", async () => {
    const { user, start } = renderStep({ ...LINKED, existing: [HERE] }, true);

    await user.click(screen.getByRole("button", { name: "Import" }));

    const question = screen.getByRole("alertdialog", {
      name: "You already have this modpack",
    });
    expect(question.textContent).toContain(
      "Cogs & Steam is already in your library.",
    );
    expect(question.textContent).toContain(
      "Replacing removes that instance with its worlds",
    );
    expect(start).not.toHaveBeenCalled();
    await user.click(screen.getByRole("button", { name: "New copy" }));
    expect(start).toHaveBeenCalledExactlyOnceWith(null);
  });

  test("names the one instance the launcher has on Replace", async () => {
    const { user, start } = renderStep({ ...LINKED, existing: [HERE] }, true);

    await user.click(screen.getByRole("button", { name: "Import" }));
    await user.click(screen.getByRole("button", { name: "Replace" }));

    expect(start).toHaveBeenCalledExactlyOnceWith("here");
  });

  test("starts nothing on Cancel", async () => {
    const { user, start } = renderStep({ ...LINKED, existing: [HERE] }, true);

    await user.click(screen.getByRole("button", { name: "Import" }));
    await user.click(screen.getByRole("button", { name: "Cancel" }));

    expect(start).not.toHaveBeenCalled();
  });

  test("has the player pick which instance to replace when the launcher has several", async () => {
    const found = { ...LINKED, existing: [HERE, COPY] };
    const { user, start } = renderStep(found, true);

    await user.click(screen.getByRole("button", { name: "Import" }));

    const replace = screen.getByRole("button", { name: "Replace" });
    expect(replace).toHaveProperty("disabled", true);
    await user.click(
      screen.getByRole("combobox", { name: "Instance to replace" }),
    );
    await user.click(screen.getByRole("option", { name: "Cogs & Steam (2)" }));
    await user.click(screen.getByRole("button", { name: "Replace" }));

    expect(start).toHaveBeenCalledExactlyOnceWith("copy");
  });
});
