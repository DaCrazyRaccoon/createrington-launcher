import type { Shown } from "../link";
import type { Place } from "../probe/scan";

export interface Row extends Shown {
  gone: boolean;
}

export interface Group {
  key: string;
  label: string;
  closed: boolean;
  rows: Row[];
}

const ORDER = [
  "toast",
  "tooltip",
  "menu",
  "dialog",
  "page",
  "region",
  "behind",
];

function rankOf(place: Place): number {
  const at = ORDER.findIndex((kind) => place.key.startsWith(kind));
  return at < 0 ? ORDER.length : at;
}

function steadyIn(rows: readonly Row[]): string {
  return rows
    .filter((row) => !row.gone && !row.place.passing)
    .map((row) => row.id)
    .join(" ");
}

/** The rows of the list after the screen changed. A passing row (a toast's) that left the screen stays until the rest of the screen changes, and the open row stays where it is, so the box a translator types in is never taken away. */
export function rowsAfter(
  before: readonly Row[],
  now: readonly Shown[],
  open: string | null = null,
): Row[] {
  const rows = now.map((shown) => ({ ...shown, gone: false }));
  const steady = steadyIn(before) === steadyIn(rows);
  const there = new Set(now.map((shown) => shown.id));
  const left = before.filter((row) => !there.has(row.id));
  const passed = left
    .filter((row) => row.id !== open && steady && row.place.passing)
    .map((row) => ({ ...row, gone: true }));
  const all = [...passed, ...rows];
  const opened = left.find((row) => row.id === open);
  if (opened) {
    const at = before
      .filter((row) => row === opened || !row.gone)
      .indexOf(opened);
    all.splice(Math.min(passed.length + at, all.length), 0, {
      ...opened,
      gone: true,
    });
  }
  return all;
}

const NOWHERE: Place = { key: "", label: "", closed: false, passing: false };

/** The row of a text the launcher does not show right now. */
export function rowOffScreen(id: string): Row {
  return { id, kind: "text", place: NOWHERE, values: [], gone: true };
}

/** The rows once another one is opened: a row that had stayed only because it was open goes. */
export function rowsWithOpen(rows: readonly Row[], open: string | null): Row[] {
  return rows.filter(
    (row) => !row.gone || row.place.passing || row.id === open,
  );
}

export function groupsOf(rows: readonly Row[]): Group[] {
  const groups = new Map<string, Group & { rank: number }>();
  for (const row of rows) {
    const passed = row.gone && row.place.passing;
    const key = passed ? `${row.place.key} gone` : row.place.key;
    let group = groups.get(key);
    if (!group) {
      group = {
        key,
        label: passed
          ? `${row.place.label}, gone from the screen`
          : row.place.label,
        closed: row.place.closed,
        rows: [],
        rank: rankOf(row.place),
      };
      groups.set(key, group);
    }
    group.rows.push(row);
  }
  return [...groups.values()]
    .sort((one, other) => one.rank - other.rank)
    .map(({ key, label, closed, rows: inGroup }) => ({
      key,
      label,
      closed,
      rows: inGroup,
    }));
}
