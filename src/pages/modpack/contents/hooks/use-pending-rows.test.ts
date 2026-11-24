import { act } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { ContentRow } from "@/lib/contents";
import { renderHookWith } from "@/test/render";
import { usePendingRows, type PendingTurn } from "./use-pending-rows";

const FIRST_LIST: ContentRow[] = [];

function renderRows() {
  const given = { instance: "pack", items: FIRST_LIST, reloaded: true };
  const rendered = renderHookWith(() =>
    usePendingRows<boolean>(given.instance, given.items, given.reloaded),
  );
  return {
    shown: () => Object.fromEntries(rendered.result.current.shown),
    start(keys: string[], value: boolean): PendingTurn {
      let turn: PendingTurn | null = null;
      act(() => {
        turn = rendered.result.current.start(keys, value);
      });
      if (!turn) throw new Error("no turn started");
      return turn;
    },
    become(next: Partial<typeof given>) {
      Object.assign(given, next);
      rendered.rerender();
    },
  };
}

describe("usePendingRows", () => {
  test("shows a value for every row of a turn from the moment it starts", () => {
    const rows = renderRows();

    rows.start(["mods/a.jar", "mods/b.jar"], false);

    expect(rows.shown()).toEqual({ "mods/a.jar": false, "mods/b.jar": false });
  });

  test("lets go of a turn that was dropped", () => {
    const rows = renderRows();
    const turn = rows.start(["mods/a.jar"], false);

    act(() => turn.drop());

    expect(rows.shown()).toEqual({});
  });

  test("holds a settled row until the list that follows has arrived", () => {
    const rows = renderRows();
    const turn = rows.start(["mods/a.jar"], false);

    act(() => turn.settle());
    expect(rows.shown()).toEqual({ "mods/a.jar": false });

    rows.become({ items: [] });
    expect(rows.shown()).toEqual({});
  });

  test("stops showing a settled row when the list could not be read again", () => {
    const rows = renderRows();
    const turn = rows.start(["mods/a.jar"], false);
    act(() => turn.settle());

    rows.become({ reloaded: false });

    expect(rows.shown()).toEqual({});
  });

  test("keeps showing a row that has not settled while the list changes under it", () => {
    const rows = renderRows();
    rows.start(["mods/a.jar"], true);

    rows.become({ items: [], reloaded: false });

    expect(rows.shown()).toEqual({ "mods/a.jar": true });
  });

  test("leaves a row to the newer turn that took it over", () => {
    const rows = renderRows();
    const older = rows.start(["mods/a.jar", "mods/b.jar"], false);
    rows.start(["mods/a.jar"], true);

    act(() => older.drop());

    expect(rows.shown()).toEqual({ "mods/a.jar": true });
  });

  test("forgets the rows of the instance it left", () => {
    const rows = renderRows();
    rows.start(["mods/a.jar"], false);

    rows.become({ instance: "other" });

    expect(rows.shown()).toEqual({});
  });
});
