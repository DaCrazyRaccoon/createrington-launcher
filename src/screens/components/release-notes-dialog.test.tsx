import { screen, within } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { ReleaseNote } from "@/lib/notes";
import type { ReleaseNotesView } from "@/screens/hooks/use-release-notes";
import { renderWith } from "@/test/render";
import { ReleaseNotesDialog } from "./release-notes-dialog";

const NEWEST: ReleaseNote = {
  version: "0.5.4",
  date: "2026-11-20",
  summary: "Imports and a faster schematic viewer.",
  changes: [
    { type: "fixed", title: "Play after a crash", description: "It works." },
    { type: "added", title: "Imports", description: "From other launchers." },
    { type: "added", title: "Shortcuts", description: "On the desktop." },
  ],
};

const MIDDLE: ReleaseNote = {
  version: "0.5.3",
  date: "not a day",
  summary: "Small fixes.",
  changes: [{ type: "removed", title: "The old log", description: "Gone." }],
};

const OLDEST: ReleaseNote = {
  version: "0.5.2",
  date: "2026-11-01",
  summary: "The first of the three.",
  changes: [],
};

function renderDialog(change: Partial<ReleaseNotesView> = {}) {
  const view: ReleaseNotesView = {
    notes: [NEWEST, MIDDLE, OLDEST],
    open: true,
    index: 0,
    show: vi.fn(),
    close: vi.fn(),
    goTo: vi.fn(),
    ...change,
  };
  return { ...renderWith(<ReleaseNotesDialog view={view} />), view };
}

function button(name: string): HTMLButtonElement {
  return screen.getByRole<HTMLButtonElement>("button", { name });
}

describe("ReleaseNotesDialog", () => {
  test("shows the newest release with its day and summary", () => {
    renderDialog();

    const dialog = screen.getByRole("dialog", {
      name: "Createrington Launcher 0.5.4",
    });
    expect(within(dialog).getByText(/^Released .*2026/)).toBeTruthy();
    expect(
      within(dialog).getByText("Imports and a faster schematic viewer."),
    ).toBeTruthy();
    expect(within(dialog).getByText("1 of 3")).toBeTruthy();
  });

  test("groups the changes by kind, Added before Fixed, and leaves out a kind with none", () => {
    renderDialog();

    const headings = screen
      .getAllByRole("heading", { level: 3 })
      .map((heading) => heading.textContent);
    expect(headings).toEqual(["Added", "Fixed"]);
    const [added, fixed] = screen.getAllByRole("list");
    expect(
      within(added)
        .getAllByRole("listitem")
        .map((item) => item.textContent),
    ).toEqual(["ImportsFrom other launchers.", "ShortcutsOn the desktop."]);
    expect(within(fixed).getByText("Play after a crash")).toBeTruthy();
  });

  test("leaves the day out when the release has none it can read", () => {
    renderDialog({ index: 1 });

    expect(
      screen.getByRole("dialog", { name: "Createrington Launcher 0.5.3" }),
    ).toBeTruthy();
    expect(screen.queryByText(/^Released/)).toBeNull();
    expect(screen.getByText("2 of 3")).toBeTruthy();
  });

  test("goes to the older release on Previous and has no newer one at the start", async () => {
    const { user, view } = renderDialog();

    expect(button("Next").disabled).toBe(true);
    await user.click(button("Previous"));

    expect(view.goTo).toHaveBeenCalledExactlyOnceWith(1);
  });

  test("goes to the newer release on Next and has no older one at the end", async () => {
    const { user, view } = renderDialog({ index: 2 });

    expect(button("Previous").disabled).toBe(true);
    await user.click(button("Next"));

    expect(view.goTo).toHaveBeenCalledExactlyOnceWith(1);
  });

  test("shows the oldest release for a place past the end of the notes", () => {
    renderDialog({ index: 7 });

    expect(
      screen.getByRole("dialog", { name: "Createrington Launcher 0.5.2" }),
    ).toBeTruthy();
  });

  test("closes on Escape", async () => {
    const { user, view } = renderDialog();

    await user.keyboard("{Escape}");

    expect(view.close).toHaveBeenCalledOnce();
  });

  test("is not there while it is closed or has no notes", () => {
    const closed = renderDialog({ open: false });
    expect(screen.queryByRole("dialog")).toBeNull();
    closed.unmount();

    renderDialog({ notes: [] });
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});
