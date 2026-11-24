import { screen, within } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { FoundInstance, LauncherScan } from "@/lib/importing";
import type { PackFilePreview } from "@/lib/modpacks";
import type { Importing } from "@/pages/library/hooks/use-import";
import type { PackFile } from "@/pages/library/hooks/use-pack-file";
import { renderWith } from "@/test/render";
import { ImportTab } from "./ImportTab";

const COGS: FoundInstance = {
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
  worlds: 2,
  memoryMb: null,
  iconUrl: null,
};

const VANILLA: FoundInstance = {
  ...COGS,
  name: "Plain",
  folder: "C:/ModrinthApp/profiles/Plain",
  loader: null,
  pack: null,
  installs: false,
  worlds: 0,
};

const MODRINTH: LauncherScan = {
  launcher: "modrinth",
  installed: true,
  found: [COGS, VANILLA],
};

const PREVIEW: PackFilePreview = {
  site: "curseforge",
  name: "All the Mods",
  version: "2.40",
  game: {
    minecraftVersion: "1.21.1",
    loader: "neoforge",
    loaderVersion: "21.1.222",
  },
  files: 412,
};

function importingWith(more: Partial<Importing> = {}): Importing {
  return {
    source: "modrinth",
    scans: {
      curseforge: { launcher: "curseforge", installed: false, found: [] },
      modrinth: MODRINTH,
      prism: "failed",
    },
    shown: [COGS, VANILLA],
    query: "",
    picked: null,
    holdings: null,
    sizes: null,
    ticked: new Set(),
    starting: false,
    failure: null,
    setSource: vi.fn(),
    setQuery: vi.fn(),
    pick: vi.fn(),
    back: vi.fn(),
    toggle: vi.fn(),
    start: vi.fn(),
    dismissFailure: vi.fn(),
    ...more,
  };
}

function fileWith(more: Partial<PackFile> = {}): PackFile {
  return {
    path: null,
    preview: null,
    reading: false,
    dragging: false,
    adding: false,
    failure: null,
    choose: vi.fn(),
    clear: vi.fn(),
    add: vi.fn(),
    dismissFailure: vi.fn(),
    ...more,
  };
}

function renderTab(
  importing: Importing,
  file: PackFile = fileWith(),
  noCurseforge = false,
) {
  const onOpenSettings = vi.fn();
  const rendered = renderWith(
    <ImportTab
      importing={importing}
      file={file}
      noCurseforge={noCurseforge}
      onClose={() => undefined}
      onOpenSettings={onOpenSettings}
    />,
  );
  return { ...rendered, importing, file, onOpenSettings };
}

function railButton(name: RegExp): HTMLElement {
  const rail = screen.getByRole("navigation", { name: "Import from" });
  return within(rail).getByRole("button", { name });
}

describe("ImportTab, the launchers", () => {
  test("counts the instances of each launcher that is installed and marks the one shown", async () => {
    const { user, importing } = renderTab(importingWith());

    expect(railButton(/^Modrinth App/).textContent).toBe("Modrinth App2");
    expect(railButton(/^CurseForge app/).textContent).toBe("CurseForge app");
    expect(railButton(/^Prism Launcher/).textContent).toBe("Prism Launcher");
    expect(railButton(/^Modrinth App/).getAttribute("aria-current")).toBe(
      "true",
    );
    expect(railButton(/^Modpack file/).getAttribute("aria-current")).toBeNull();

    await user.click(railButton(/^Modpack file/));

    expect(importing.setSource).toHaveBeenCalledWith("file");
  });

  test("lists the instances with their modpack, game, worlds and last day played, and picks the clicked one", async () => {
    const { user, importing } = renderTab(importingWith());

    const cogs = screen.getByRole("button", { name: "Import Cogs & Steam" });
    expect(
      within(cogs).getByText("Cogs & Steam 2.1.0 · NeoForge 1.21.1"),
    ).toBeTruthy();
    expect(within(cogs).getByText("2 worlds")).toBeTruthy();
    expect(within(cogs).getByText("Never played")).toBeTruthy();
    const plain = screen.getByRole("button", { name: "Import Plain" });
    expect(
      within(plain).getByText("No linked modpack · Minecraft 1.21.1"),
    ).toBeTruthy();
    expect(within(plain).getByText("No worlds")).toBeTruthy();
    expect(screen.getByText("2 instances in the Modrinth App")).toBeTruthy();

    await user.click(plain);

    expect(importing.pick).toHaveBeenCalledWith(VANILLA);
  });

  test("says why a launcher shows nothing: not installed, no instances, or no match", () => {
    const missing = renderTab(importingWith({ source: "curseforge" }));
    expect(
      screen.getByText("The CurseForge app is not installed on this computer."),
    ).toBeTruthy();
    expect(
      screen.getByRole("textbox", {
        name: "Search the instances of the CurseForge app",
      }),
    ).toHaveProperty("disabled", true);
    missing.unmount();

    const empty = renderTab(
      importingWith({
        scans: { modrinth: { ...MODRINTH, found: [] } },
        shown: [],
      }),
    );
    expect(screen.getByText("The Modrinth App has no instances.")).toBeTruthy();
    empty.unmount();

    renderTab(importingWith({ query: "sky", shown: [] }));
    expect(screen.getByText("Nothing matches.")).toBeTruthy();
    expect(
      screen.getByRole("textbox", {
        name: "Search the instances of the Modrinth App",
      }),
    ).toHaveProperty("disabled", false);
  });

  test("hands on what is typed into the search of the launcher", async () => {
    const { user, importing } = renderTab(importingWith());

    await user.type(
      screen.getByRole("textbox", {
        name: "Search the instances of the Modrinth App",
      }),
      "c",
    );

    expect(importing.setQuery).toHaveBeenCalledWith("c");
  });

  test("shows the failure of the launcher and dismisses it there", async () => {
    const file = fileWith({ failure: "This file is not a modpack." });
    const { user, importing } = renderTab(
      importingWith({ failure: "The instances could not be read." }),
      file,
    );

    expect(screen.getByRole("alert").textContent).toBe(
      "The instances could not be read.",
    );

    await user.click(screen.getByRole("button", { name: "Dismiss" }));

    expect(importing.dismissFailure).toHaveBeenCalledTimes(1);
    expect(file.dismissFailure).not.toHaveBeenCalled();
  });
});

describe("ImportTab, a modpack file", () => {
  test("offers to choose a file and adds nothing before one is read", async () => {
    const { user, file } = renderTab(importingWith({ source: "file" }));

    expect(screen.getByText("Drop a modpack file here")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Add" })).toHaveProperty(
      "disabled",
      true,
    );

    await user.click(screen.getByRole("button", { name: "Choose file" }));

    expect(file.choose).toHaveBeenCalledTimes(1);
  });

  test("shows what the file says of itself, adds it, and lets another one be chosen", async () => {
    const { user, file } = renderTab(
      importingWith({ source: "file" }),
      fileWith({ path: "C:/Downloads/atm.zip", preview: PREVIEW }),
    );

    expect(screen.getByText("All the Mods")).toBeTruthy();
    expect(
      screen.getByText("CurseForge · 2.40 · NeoForge 1.21.1 · 412 files"),
    ).toBeTruthy();
    expect(screen.getByText("C:/Downloads/atm.zip")).toBeTruthy();

    await user.click(screen.getByRole("button", { name: "Add" }));
    await user.click(
      screen.getByRole("button", { name: "Choose another file" }),
    );

    expect(file.add).toHaveBeenCalledTimes(1);
    expect(file.clear).toHaveBeenCalledTimes(1);
  });

  test("does not add a CurseForge file while CurseForge is not available, and leads to Settings", async () => {
    const { user, onOpenSettings } = renderTab(
      importingWith({ source: "file" }),
      fileWith({ path: "C:/Downloads/atm.zip", preview: PREVIEW }),
      true,
    );

    expect(screen.getByRole("alert").textContent).toContain(
      "CurseForge is not available",
    );
    expect(screen.getByRole("button", { name: "Add" })).toHaveProperty(
      "disabled",
      true,
    );

    await user.click(screen.getByRole("button", { name: "Open Settings" }));

    expect(onOpenSettings).toHaveBeenCalledTimes(1);
  });

  test("shows the failure of the file and dismisses it there", async () => {
    const file = fileWith({ failure: "This file is not a modpack." });
    const { user, importing } = renderTab(
      importingWith({
        source: "file",
        failure: "The instances could not be read.",
      }),
      file,
    );

    expect(screen.getByRole("alert").textContent).toBe(
      "This file is not a modpack.",
    );

    await user.click(screen.getByRole("button", { name: "Dismiss" }));

    expect(file.dismissFailure).toHaveBeenCalledTimes(1);
    expect(importing.dismissFailure).not.toHaveBeenCalled();
  });
});
