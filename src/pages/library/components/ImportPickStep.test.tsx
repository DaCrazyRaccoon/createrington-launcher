import { Dialog } from "@createrington/ui";
import { screen } from "@testing-library/react";
import { describe, expect, test } from "vitest";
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
  createrington: null,
  installs: true,
  lastPlayed: null,
  worlds: 1,
  memoryMb: null,
  iconUrl: null,
};

const UNLINKED: FoundInstance = { ...LINKED, pack: null, installs: false };

const OURS: FoundInstance = { ...LINKED, createrington: "createrington" };

const WORLDS: ImportHolding = {
  kind: "worlds",
  entries: ["saves"],
  count: 1,
  memoryMb: null,
  second: 0,
  off: 0,
  names: ["New World"],
};

function renderStep(found: FoundInstance, ticked: boolean) {
  const importing = {
    picked: found,
    holdings: [WORLDS],
    sizes: [{ kind: "worlds", bytes: 4_900_000_000 }],
    ticked: new Set(ticked ? ["worlds"] : []),
    starting: false,
    failure: null,
    back: () => undefined,
    toggle: () => undefined,
    start: () => undefined,
    dismissFailure: () => undefined,
  } as unknown as Importing;
  return renderWith(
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
}

describe("ImportPickStep", () => {
  test("says the modpack of a site is installed before the copy", () => {
    renderStep(LINKED, true);

    expect(
      screen.getByText("Installs the modpack, then copies 4.9 GB"),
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

  test("only copies into a Createrington instance that is ready to play", () => {
    renderStep({ ...OURS, installs: false }, true);

    expect(screen.getByText("Copies 4.9 GB")).toBeTruthy();
    expect(
      screen.getByText(/What you tick is copied into your Createrington/),
    ).toBeTruthy();
  });

  test("says the Createrington modpack is installed first when the scan says so", () => {
    renderStep(OURS, true);

    expect(
      screen.getByText("Installs the modpack, then copies 4.9 GB"),
    ).toBeTruthy();
    expect(
      screen.getByText(/The launcher installs it and copies what you tick/),
    ).toBeTruthy();
  });
});
