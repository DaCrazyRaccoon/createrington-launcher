import type { ReleaseNotes } from "./generated/ReleaseNotes";
import { dateLabel } from "./format";
import { invoke } from "./invoke";

export type { ChangeKind } from "./generated/ChangeKind";
export type { ReleaseNote } from "./generated/ReleaseNote";
export type { ReleaseNotes };

const DAY: Intl.DateTimeFormatOptions = {
  year: "numeric",
  month: "long",
  day: "numeric",
};

export function getReleaseNotes(): Promise<ReleaseNotes> {
  return invoke<ReleaseNotes>("release_notes");
}

export function markReleaseNotesSeen(): Promise<void> {
  return invoke<void>("release_notes_seen");
}

export function releaseDay(date: string): string | null {
  const day = new Date(`${date}T12:00:00`);
  return Number.isNaN(day.getTime()) ? null : dateLabel(day, DAY);
}
