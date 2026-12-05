import { expect, test } from "vitest";
import type { Shown } from "../link";
import { groupsOf, rowsAfter, rowsWithOpen } from "./screen";

const place = (key: string, label: string, more = {}) => ({
  key,
  label,
  closed: false,
  passing: false,
  ...more,
});
const PAGE = place("page", "Page");
const TOAST = place("toast", "Toast", { passing: true });
const BEHIND = place("behind", "Behind the dialog", { closed: true });
const DIALOG = place("dialog:Settings", "Dialog: Settings");

const shown = (id: string, at = PAGE): Shown => ({
  id,
  kind: "text",
  place: at,
  values: [{}],
});

test("keeps the rows of a toast that left, until the screen changes", () => {
  const withToast = rowsAfter([], [shown("saved", TOAST), shown("title")]);
  const toastGone = rowsAfter(withToast, [shown("title")]);

  expect(toastGone.map((row) => [row.id, row.gone])).toEqual([
    ["saved", true],
    ["title", false],
  ]);
  expect(rowsAfter(toastGone, [shown("title")])).toEqual(toastGone);

  const moved = rowsAfter(toastGone, [shown("other")]);
  expect(moved.map((row) => row.id)).toEqual(["other"]);
});

test("keeps the open row where it is when its text leaves the screen, until another is opened", () => {
  const before = rowsAfter(
    [],
    [shown("title", DIALOG), shown("reset", DIALOG), shown("save", DIALOG)],
  );

  const left = rowsAfter(
    before,
    [shown("title", DIALOG), shown("save", DIALOG)],
    "reset",
  );
  expect(left.map((row) => [row.id, row.gone])).toEqual([
    ["title", false],
    ["reset", true],
    ["save", false],
  ]);
  expect(groupsOf(left).map((group) => group.label)).toEqual([
    "Dialog: Settings",
  ]);
  expect(
    rowsAfter(left, [shown("other")], "reset").map((row) => row.id),
  ).toEqual(["other", "reset"]);

  expect(rowsWithOpen(left, "title").map((row) => row.id)).toEqual([
    "title",
    "save",
  ]);
  expect(
    rowsAfter(before, [shown("title", DIALOG)]).map((row) => row.id),
  ).toEqual(["title"]);
});

test("opening another row leaves the rows of a toast that left", () => {
  const gone = rowsAfter(
    rowsAfter([], [shown("saved", TOAST), shown("title")]),
    [shown("title")],
  );

  expect(rowsWithOpen(gone, "title").map((row) => row.id)).toEqual([
    "saved",
    "title",
  ]);
});

test("a toast that comes back is on the screen again", () => {
  const gone = rowsAfter(
    rowsAfter([], [shown("saved", TOAST), shown("title")]),
    [shown("title")],
  );
  const back = rowsAfter(gone, [shown("saved", TOAST), shown("title")]);

  expect(back.map((row) => [row.id, row.gone])).toEqual([
    ["saved", false],
    ["title", false],
  ]);
});

test("groups the rows by what they sit in, what is in front first", () => {
  const rows = rowsAfter(
    [],
    [
      shown("play", BEHIND),
      shown("title", DIALOG),
      shown("saved", TOAST),
      shown("folders", DIALOG),
    ],
  );

  expect(
    groupsOf(rows).map((group) => [
      group.label,
      group.closed,
      group.rows.map((row) => row.id).join(" "),
    ]),
  ).toEqual([
    ["Toast", false, "saved"],
    ["Dialog: Settings", false, "title folders"],
    ["Behind the dialog", true, "play"],
  ]);
});

test("names the group of a toast that left", () => {
  const gone = rowsAfter(
    rowsAfter([], [shown("saved", TOAST), shown("title")]),
    [shown("title")],
  );

  expect(groupsOf(gone).map((group) => group.label)).toEqual([
    "Toast, gone from the screen",
    "Page",
  ]);
});
