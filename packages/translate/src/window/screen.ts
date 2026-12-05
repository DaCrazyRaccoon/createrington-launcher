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

export function rowsAfter(
  before: readonly Row[],
  now: readonly Shown[],
): Row[] {
  const rows = now.map((shown) => ({ ...shown, gone: false }));
  if (steadyIn(before) !== steadyIn(rows)) return rows;
  const there = new Set(now.map((shown) => shown.id));
  const gone = before
    .filter((row) => row.place.passing && !there.has(row.id))
    .map((row) => ({ ...row, gone: true }));
  return [...gone, ...rows];
}

export function groupsOf(rows: readonly Row[]): Group[] {
  const groups = new Map<string, Group & { rank: number }>();
  for (const row of rows) {
    const key = row.gone ? `${row.place.key} gone` : row.place.key;
    let group = groups.get(key);
    if (!group) {
      group = {
        key,
        label: row.gone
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
