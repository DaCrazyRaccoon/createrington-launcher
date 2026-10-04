import { invoke } from "@tauri-apps/api/core";

export type NoteKind = "added" | "improved" | "fixed" | "changed" | "removed";

export interface NoteChange {
  type: NoteKind;
  title: string;
  description: string;
}

export interface ReleaseNote {
  version: string;
  date: string;
  summary: string;
  changes: NoteChange[];
}

export interface ReleaseNotes {
  notes: ReleaseNote[];
  unseen: boolean;
}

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
  return Number.isNaN(day.getTime())
    ? null
    : day.toLocaleDateString(undefined, DAY);
}
