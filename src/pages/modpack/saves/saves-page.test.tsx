import { i18n } from "@lingui/core";
import { screen, within } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { MainAction } from "@/hooks/use-main-action";
import { PLAYING_HINT } from "@/lib/main-action";
import type { Backup, WorldRow } from "@/lib/saves";
import type { Saves } from "@/pages/modpack/saves/hooks/use-saves";
import { renderWith } from "@/test/render";
import { SavesPage } from "./saves-page";

const BASE: WorldRow = {
  iconUrl: null,
  folder: "New World",
  name: "New World",
  lastPlayedMs: null,
  mode: "survival",
  hardcore: false,
  cheats: false,
  version: "1.21.1",
  playedSeconds: 7200,
  seed: "42",
  iconAt: null,
  inGame: false,
  damaged: false,
};

const FACTORY: WorldRow = { ...BASE, folder: "factory", name: "The Factory" };

const NIGHTLY: Backup = {
  file: "2026-11-20_New World.zip",
  folder: "New World",
  name: "New World",
  madeAt: 1_795_000_000,
  bytes: 4_096,
  automatic: false,
};

const OF_FACTORY: Backup = {
  ...NIGHTLY,
  file: "2026-11-21_factory.zip",
  folder: "factory",
  name: "The Factory",
};

function renderPage(saves: Partial<Saves> = {}, action: object = {}) {
  const handlers = {
    retry: vi.fn(),
    refresh: vi.fn(),
    backUp: vi.fn(() => Promise.resolve(true)),
    restore: vi.fn(() => Promise.resolve(true)),
    duplicate: vi.fn(() => Promise.resolve(true)),
    rename: vi.fn(() => Promise.resolve(true)),
    remove: vi.fn(() => Promise.resolve(true)),
    removeBackup: vi.fn(() => Promise.resolve(true)),
    openWorld: vi.fn(),
    revealBackup: vi.fn(),
    openFolder: vi.fn(),
  };
  const playWorld = vi.fn();
  const shown: Saves = {
    worlds: [BASE, FACTORY],
    backups: [NIGHTLY, OF_FACTORY],
    sizes: { "New World": 2_500_000 },
    failed: false,
    error: null,
    refreshing: false,
    working: {},
    ...handlers,
    ...saves,
  };
  const rendered = renderWith(
    <SavesPage
      instance="pack"
      saves={shown}
      action={
        {
          playing: false,
          busy: false,
          refusal: null,
          label: "Play",
          game: { minecraftVersion: "1.21.1" },
          playWorld,
          ...action,
        } as unknown as MainAction
      }
      gameElsewhere={false}
      notice={null}
    />,
  );
  return { ...rendered, ...handlers, playWorld };
}

function rowOf(name: string): HTMLElement {
  const row = screen.getByText(name).closest("li");
  if (!row) throw new Error(`No row shows ${name}`);
  return row;
}

function tab(name: "Worlds" | "Backups"): HTMLElement {
  return screen.getByRole("tab", { name: new RegExp(`^${name}`) });
}

describe("SavesPage, the lists", () => {
  test("shows each world with its playtime, size and newest backup", () => {
    renderPage();

    const row = rowOf("New World");
    expect(within(row).getByText("Not played yet")).toBeTruthy();
    expect(within(row).getByText("2 hours played")).toBeTruthy();
    expect(within(row).getByText("2.5 MB")).toBeTruthy();
    expect(within(row).getByText(/^Backed up /)).toBeTruthy();
    expect(within(rowOf("The Factory")).getByText("factory")).toBeTruthy();
    expect(within(tab("Worlds")).getByText("2")).toBeTruthy();
  });

  test("holds the place of the worlds until both lists are read", () => {
    renderPage({ backups: null });

    expect(
      screen
        .getByRole("region", { name: "Saves" })
        .querySelector("[aria-busy]"),
    ).toBeTruthy();
    expect(screen.queryByText("New World")).toBeNull();
    expect(screen.queryByText("No worlds yet")).toBeNull();
  });

  test("says in the words Rust gave that the worlds could not be read, and asks again", async () => {
    const { user, retry } = renderPage({
      worlds: null,
      backups: null,
      failed: true,
      error: { kind: "io", message: "The saves folder is locked." },
    });

    expect(screen.getByRole("alert").textContent).toContain(
      "The saves folder is locked.",
    );

    await user.click(screen.getByRole("button", { name: "Try again" }));

    expect(retry).toHaveBeenCalledTimes(1);
  });

  test("tells an instance without worlds from one without backups", async () => {
    const { user } = renderPage({ worlds: [], backups: [] });

    expect(screen.getByText("No worlds yet")).toBeTruthy();

    await user.click(tab("Backups"));

    expect(screen.getByText("No backups yet")).toBeTruthy();
  });

  test("narrows the worlds to what the search matches, by name or folder", async () => {
    const { user } = renderPage();
    const search = screen.getByRole("textbox", { name: "Search the worlds" });

    await user.type(search, "factory");
    expect(screen.queryByText("New World")).toBeNull();
    expect(screen.getByText("The Factory")).toBeTruthy();

    await user.type(search, "x");
    expect(screen.getByText("No results")).toBeTruthy();
  });

  test("opens the folder of the tab that is shown", async () => {
    const { user, openFolder } = renderPage();

    await user.click(
      screen.getByRole("button", { name: "Open the saves folder" }),
    );
    await user.click(tab("Backups"));
    await user.click(
      screen.getByRole("button", { name: "Open the backups folder" }),
    );

    expect(openFolder.mock.calls).toEqual([[false], [true]]);
  });
});

describe("SavesPage, a world", () => {
  test("starts the game in the world of the row", async () => {
    const { user, playWorld } = renderPage();

    await user.click(screen.getByRole("button", { name: "Play The Factory" }));

    expect(playWorld).toHaveBeenCalledWith("factory");
  });

  test("blocks Play and the changes of a world while the game runs", async () => {
    const { user, playWorld, backUp } = renderPage({}, { playing: true });
    const play = screen.getByRole("button", { name: "Play New World" });

    expect(play.getAttribute("aria-disabled")).toBe("true");
    await user.click(play);
    expect(playWorld).not.toHaveBeenCalled();

    await user.click(
      screen.getByRole("button", { name: "Actions for New World" }),
    );
    expect(screen.getByText(i18n._(PLAYING_HINT))).toBeTruthy();
    const item = screen.getByRole("menuitem", { name: "Back up" });
    expect(item.getAttribute("aria-disabled")).toBe("true");
    await user.click(item);
    expect(backUp).not.toHaveBeenCalled();
  });

  test("backs up the world from its menu", async () => {
    const { user, backUp } = renderPage();

    await user.click(
      screen.getByRole("button", { name: "Actions for The Factory" }),
    );
    await user.click(screen.getByRole("menuitem", { name: "Back up" }));

    expect(backUp).toHaveBeenCalledWith("factory");
  });

  test("shows the backups of one world and every backup again once the filter is cleared", async () => {
    const { user } = renderPage();

    await user.click(
      screen.getByRole("button", { name: "Actions for The Factory" }),
    );
    await user.click(screen.getByRole("menuitem", { name: /^Backups/ }));

    expect(screen.getByText("Backups of The Factory")).toBeTruthy();
    expect(screen.getByText(OF_FACTORY.file)).toBeTruthy();
    expect(screen.queryByText(NIGHTLY.file)).toBeNull();

    await user.click(screen.getByRole("button", { name: "Show every backup" }));

    expect(screen.getByText(NIGHTLY.file)).toBeTruthy();
  });

  test("asks before it deletes a world and says what happens to its backups", async () => {
    const { user, remove } = renderPage();

    await user.click(
      screen.getByRole("button", { name: "Actions for New World" }),
    );
    await user.click(screen.getByRole("menuitem", { name: "Delete" }));
    const alert = screen.getByRole("alertdialog");

    expect(within(alert).getByText("Delete New World?")).toBeTruthy();
    expect(
      within(alert).getByText(
        "The world is moved to the recycle bin. Its backup is kept.",
      ),
    ).toBeTruthy();
    expect(remove).not.toHaveBeenCalled();

    await user.click(within(alert).getByRole("button", { name: "Delete" }));

    expect(remove).toHaveBeenCalledWith("New World");
  });
});

describe("SavesPage, a backup", () => {
  test("restores a backup in place of its world once the player picks Replace", async () => {
    const { user, restore } = renderPage();

    await user.click(tab("Backups"));
    await user.click(
      screen.getByRole("button", { name: "Restore The Factory" }),
    );
    const alert = screen.getByRole("alertdialog");
    expect(within(alert).getByText("Restore The Factory?")).toBeTruthy();
    expect(restore).not.toHaveBeenCalled();

    await user.click(within(alert).getByRole("button", { name: "Replace" }));

    expect(restore).toHaveBeenCalledWith(OF_FACTORY.file, "replace");
  });

  test("cannot restore a zip that holds no world", async () => {
    const { user } = renderPage({
      backups: [{ ...NIGHTLY, folder: null, name: null, file: "notes.zip" }],
    });

    await user.click(tab("Backups"));
    const restore = screen.getByRole("button", { name: "Restore notes" });

    expect(restore.getAttribute("aria-disabled")).toBe("true");
    expect(screen.getByText("Not a world")).toBeTruthy();
    await user.click(restore);
    expect(screen.queryByRole("alertdialog")).toBeNull();
  });
});
