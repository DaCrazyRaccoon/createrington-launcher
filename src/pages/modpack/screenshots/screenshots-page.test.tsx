import { screen, within } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { ScreenshotRow } from "@/lib/screenshots";
import type { Screenshots } from "@/pages/modpack/screenshots/hooks/use-screenshots";
import { renderWith } from "@/test/render";
import { sizeEveryElement } from "@/test/sized";
import { ScreenshotsPage } from "./screenshots-page";

function shotOn(day: number): ScreenshotRow {
  return {
    thumbnailUrl: `thumbnail-${day}.png`,
    url: `screenshot-${day}.png`,
    name: `2020-03-0${day}_10.00.00.png`,
    taken: { year: 2020, month: 3, day, hour: 10, minute: 0, second: 0 },
    modifiedAt: 0,
    bytes: 1024,
    thumbnailMade: true,
  };
}

const SHOTS = [shotOn(3), shotOn(2), shotOn(1)];

function renderPage(more: Partial<Screenshots> = {}) {
  const handlers = {
    retry: vi.fn(),
    remove: vi.fn(() => Promise.resolve(true)),
    copy: vi.fn(() => Promise.resolve(true)),
    reveal: vi.fn(),
    openFolder: vi.fn(),
  };
  const page = (rows: ScreenshotRow[] | null) => (
    <ScreenshotsPage
      instance="pack"
      screenshots={{
        failed: false,
        error: null,
        ...handlers,
        ...more,
        rows,
      }}
      notice={null}
    />
  );
  const rendered = renderWith(
    page("rows" in more ? (more.rows ?? null) : SHOTS),
  );
  return {
    ...rendered,
    ...handlers,
    list: (rows: ScreenshotRow[]) => rendered.rerender(page(rows)),
  };
}

function tiles(): HTMLElement[] {
  return within(
    screen.getByRole("region", { name: "Screenshots" }),
  ).queryAllByRole("button", { name: /^Screenshot from / });
}

function viewer(): HTMLElement {
  return screen.getByRole("dialog");
}

sizeEveryElement(1000, 600);

describe("ScreenshotsPage", () => {
  test("shows a tile for every screenshot", () => {
    renderPage();

    expect(tiles()).toHaveLength(3);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  test("names a screenshot of today in a sentence and captions it on its own", () => {
    const now = new Date();
    const taken = {
      year: now.getFullYear(),
      month: now.getMonth() + 1,
      day: now.getDate(),
      hour: 0,
      minute: 0,
      second: 0,
    };
    renderPage({ rows: [{ ...shotOn(1), taken }] });

    expect(
      screen.getByRole("button", { name: /^Screenshot from today, / }),
    ).toBeTruthy();
    expect(screen.getByText(/^Today, /)).toBeTruthy();
  });

  test("holds the place of the tiles while the screenshots are being read", () => {
    renderPage({ rows: null });

    expect(tiles()).toHaveLength(0);
    expect(screen.queryByText("No screenshots yet")).toBeNull();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  test("says how to take one when there is none", () => {
    renderPage({ rows: [] });

    expect(screen.getByText("No screenshots yet")).toBeTruthy();
    expect(screen.getByText(/Press F2 in the game/)).toBeTruthy();
  });

  test("says in the words Rust gave that the screenshots could not be read, and asks again", async () => {
    const { user, retry } = renderPage({
      rows: null,
      failed: true,
      error: { kind: "io", message: "The folder is locked." },
    });

    expect(screen.getByRole("alert").textContent).toContain(
      "The folder is locked.",
    );

    await user.click(screen.getByRole("button", { name: "Try again" }));

    expect(retry).toHaveBeenCalledTimes(1);
  });

  test("opens the folder from the header", async () => {
    const { user, openFolder } = renderPage();

    await user.click(
      screen.getByRole("button", { name: "Open the screenshots folder" }),
    );

    expect(openFolder).toHaveBeenCalledTimes(1);
  });

  test("opens the screenshot that was clicked and steps to its neighbours", async () => {
    const { user } = renderPage();

    await user.click(tiles()[1]);
    expect(
      within(viewer()).getByText(`${SHOTS[1].name} · 2 of 3`),
    ).toBeTruthy();

    await user.click(
      within(viewer()).getByRole("button", { name: "Next screenshot" }),
    );
    expect(
      within(viewer()).getByText(`${SHOTS[2].name} · 3 of 3`),
    ).toBeTruthy();

    await user.click(within(viewer()).getByRole("button", { name: "Close" }));
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  test("deletes and reveals the screenshot that is open", async () => {
    const { user, remove, reveal } = renderPage();
    await user.click(tiles()[1]);

    await user.click(
      within(viewer()).getByRole("button", {
        name: "Show in folder",
      }),
    );
    await user.click(within(viewer()).getByRole("button", { name: "Delete" }));
    await user.click(
      within(screen.getByRole("alertdialog")).getByRole("button", {
        name: "Delete",
      }),
    );

    expect(reveal).toHaveBeenCalledWith(SHOTS[1].name);
    expect(remove).toHaveBeenCalledWith(SHOTS[1].name);
  });

  test("stays at the place of a screenshot that left the list, and closes with the last one", async () => {
    const { user, list } = renderPage();
    await user.click(tiles()[1]);

    list([SHOTS[0], SHOTS[2]]);
    expect(
      within(viewer()).getByText(`${SHOTS[2].name} · 2 of 2`),
    ).toBeTruthy();

    list([SHOTS[0]]);
    expect(
      within(viewer()).getByText(`${SHOTS[0].name} · 1 of 1`),
    ).toBeTruthy();

    list([]);
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});
