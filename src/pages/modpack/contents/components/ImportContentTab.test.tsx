import { screen, within } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { ImportFile } from "@/lib/contentImport";
import type { ContentImport } from "@/pages/modpack/contents/hooks/use-content-import";
import { renderWith } from "@/test/render";
import { ImportContentTab } from "./ImportContentTab";

const BASE = {
  path: "C:/Downloads/sodium-0.6.1.jar",
  fileName: "sodium-0.6.1.jar",
  size: 1_300_000,
  title: "Sodium",
  version: "0.6.1",
  project: null,
};

const ADDED: ImportFile = {
  ...BASE,
  verdict: "add",
  folder: "mods",
  replaces: "mods/sodium-0.6.0.jar.disabled",
};

const SHADER: ImportFile = {
  ...BASE,
  path: "C:/Downloads/bsl.zip",
  fileName: "bsl.zip",
  title: "BSL",
  version: null,
  verdict: "add",
  folder: "shaderpacks",
  replaces: null,
};

const HELD: ImportFile = {
  ...BASE,
  path: "C:/Downloads/jade.jar",
  title: "Jade",
  verdict: "installed",
  at: "mods/jade.jar",
};

const PACK: ImportFile = {
  ...BASE,
  path: "C:/Downloads/pack.mrpack",
  title: "A pack",
  verdict: "modpack",
};

const TWICE: ImportFile = {
  ...BASE,
  path: "C:/Downloads/copy.jar",
  title: "Copy",
  verdict: "twice",
  of: "sodium-0.6.1.jar",
};

function renderTab(
  importing: Partial<ContentImport> = {},
  more: { dragging?: boolean; blocked?: boolean } = {},
) {
  const handlers = {
    take: vi.fn(),
    choose: vi.fn(),
    add: vi.fn(),
    dismissFailure: vi.fn(),
  };
  const onClose = vi.fn();
  const rendered = renderWith(
    <ImportContentTab
      importing={{
        files: null,
        reading: false,
        adding: false,
        failure: null,
        canAdd: false,
        ...handlers,
        ...importing,
      }}
      dragging={more.dragging ?? false}
      blocked={more.blocked ?? false}
      onClose={onClose}
    />,
  );
  return { ...rendered, ...handlers, onClose };
}

function rowOf(title: string): HTMLElement {
  const row =
    screen.getByText(title).parentElement?.parentElement?.parentElement;
  if (!row) throw new Error(`No row shows ${title}`);
  return row;
}

function addButton(): HTMLButtonElement {
  return screen.getByRole("button", { name: "Add" });
}

describe("ImportContentTab", () => {
  test("asks for files before any was picked", async () => {
    const { user, choose } = renderTab();

    expect(
      screen.getByText("Drop mods, resource packs or shaders here"),
    ).toBeTruthy();
    expect(addButton().disabled).toBe(true);

    await user.click(screen.getByRole("button", { name: "Choose files" }));

    expect(choose).toHaveBeenCalledTimes(1);
  });

  test("holds the file dialog back while the picked files are being read", () => {
    renderTab({ reading: true });

    expect(
      screen.getByRole<HTMLButtonElement>("button", { name: "Choose files" })
        .disabled,
    ).toBe(true);
  });

  test("says of each file what adding it would do", () => {
    renderTab({ files: [ADDED, SHADER, HELD, PACK, TWICE], canAdd: true });

    expect(within(rowOf("Sodium")).getByText("Mod")).toBeTruthy();
    expect(
      within(rowOf("Sodium")).getByText("Replaces sodium-0.6.0.jar.disabled"),
    ).toBeTruthy();
    expect(
      within(rowOf("Sodium")).getByText("0.6.1 · sodium-0.6.1.jar · 1.3 MB"),
    ).toBeTruthy();
    expect(within(rowOf("BSL")).getByText("Shader")).toBeTruthy();
    expect(within(rowOf("BSL")).queryByText(/^Replaces/)).toBeNull();
    expect(within(rowOf("Jade")).getByText("Installed")).toBeTruthy();
    expect(
      within(rowOf("A pack")).getByText("A modpack, add it from the Library"),
    ).toBeTruthy();
    expect(
      within(rowOf("Copy")).getByText("Same as sodium-0.6.1.jar"),
    ).toBeTruthy();
    expect(screen.getByText("2 of 5 files will be added")).toBeTruthy();
  });

  test("marks a file no site knows as custom, but not one that is no content", () => {
    renderTab({ files: [ADDED, PACK] });

    expect(within(rowOf("Sodium")).getByText("Custom")).toBeTruthy();
    expect(within(rowOf("A pack")).queryByText("Custom")).toBeNull();
  });

  test("adds the files, takes more and closes", async () => {
    const { user, add, choose, onClose } = renderTab({
      files: [ADDED],
      canAdd: true,
    });

    await user.click(addButton());
    await user.click(screen.getByRole("button", { name: "Choose more files" }));
    await user.click(screen.getByRole("button", { name: "Cancel" }));

    expect(add).toHaveBeenCalledTimes(1);
    expect(choose).toHaveBeenCalledTimes(1);
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  test("cannot add while nothing would be added, while it adds, or while the content is locked", () => {
    const nothing = renderTab({ files: [HELD], canAdd: false });
    expect(addButton().disabled).toBe(true);
    nothing.unmount();

    const adding = renderTab({ files: [ADDED], canAdd: true, adding: true });
    expect(
      screen
        .getAllByRole<HTMLButtonElement>("button")
        .filter((button) => !button.disabled)
        .map((button) => button.textContent),
    ).toEqual(["Cancel"]);
    adding.unmount();

    renderTab({ files: [ADDED], canAdd: true }, { blocked: true });
    expect(addButton().disabled).toBe(true);
  });

  test("shows why the files could not be read or added until it is dismissed", async () => {
    const { user, dismissFailure } = renderTab({
      files: [ADDED],
      failure: "The mods folder is locked.",
    });

    expect(screen.getByRole("alert").textContent).toBe(
      "The mods folder is locked.",
    );

    await user.click(screen.getByRole("button", { name: "Dismiss" }));

    expect(dismissFailure).toHaveBeenCalledTimes(1);
  });

  test("says that files dragged over a filled list are added to it", () => {
    const still = renderTab({ files: [ADDED] });
    expect(screen.queryByText("Drop to add these files too")).toBeNull();
    still.unmount();

    renderTab({ files: [ADDED] }, { dragging: true });
    expect(screen.getByText("Drop to add these files too")).toBeTruthy();
  });
});
