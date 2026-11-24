import { dayInSentence } from "./format";
import type { Backup } from "./generated/Backup";
import type { GameMode } from "./generated/GameMode";
import type { Restore } from "./generated/Restore";
import type { WorldRow } from "./generated/WorldRow";
import { invokeFor } from "./instances";
import { playedLabel } from "./overview";

export type { Backup, GameMode, Restore, WorldRow };

export const MAX_WORLD_NAME = 32;

const SECONDS_PER_MINUTE = 60;

export const MODE_LABELS: Record<GameMode, string> = {
  survival: "Survival",
  creative: "Creative",
  adventure: "Adventure",
  spectator: "Spectator",
};

const RELEASE = /^\d+(\.\d+)*$/;

export function listWorlds(instance: string): Promise<WorldRow[]> {
  return invokeFor<WorldRow[]>("saves_list", instance);
}

export function worldSizes(instance: string): Promise<Record<string, number>> {
  return invokeFor<Record<string, number>>("saves_sizes", instance);
}

export function listBackups(instance: string): Promise<Backup[]> {
  return invokeFor<Backup[]>("saves_backups", instance);
}

export function backUpWorld(instance: string, folder: string): Promise<Backup> {
  return invokeFor<Backup>("save_back_up", instance, { folder });
}

export function restoreBackup(
  instance: string,
  file: string,
  how: Restore,
): Promise<string> {
  return invokeFor<string>("save_restore", instance, { file, how });
}

export function duplicateWorld(
  instance: string,
  folder: string,
): Promise<string> {
  return invokeFor<string>("save_duplicate", instance, { folder });
}

export function renameWorld(
  instance: string,
  folder: string,
  name: string,
): Promise<void> {
  return invokeFor<void>("save_rename", instance, { folder, name });
}

export function deleteWorld(instance: string, folder: string): Promise<void> {
  return invokeFor<void>("save_delete", instance, { folder });
}

export function deleteBackup(instance: string, file: string): Promise<void> {
  return invokeFor<void>("save_backup_delete", instance, { file });
}

export function openWorldFolder(
  instance: string,
  folder: string,
): Promise<void> {
  return invokeFor<void>("save_folder_open", instance, { folder });
}

export function revealBackup(instance: string, file: string): Promise<void> {
  return invokeFor<void>("save_backup_reveal", instance, { file });
}

export function openSavesFolder(
  instance: string,
  backups: boolean,
): Promise<void> {
  return invokeFor<void>("saves_folder_open", instance, { backups });
}

export function isNewerVersion(version: string | null, than: string | null) {
  if (!version || !than || !RELEASE.test(version) || !RELEASE.test(than)) {
    return false;
  }
  const one = version.split(".").map(Number);
  const other = than.split(".").map(Number);
  for (let at = 0; at < Math.max(one.length, other.length); at++) {
    const difference = (one[at] ?? 0) - (other[at] ?? 0);
    if (difference !== 0) return difference > 0;
  }
  return false;
}

export function isValidWorldName(name: string): boolean {
  const trimmed = name.trim();
  return trimmed.length > 0 && [...trimmed].length <= MAX_WORLD_NAME;
}

export function backupMatches(
  backup: Backup,
  query: string,
  worldName?: string,
): boolean {
  const wanted = query.trim().toLowerCase();
  if (!wanted) return true;
  return [backup.name, backup.folder, backup.file, worldName].some((text) =>
    text?.toLowerCase().includes(wanted),
  );
}

export function worldMatches(world: WorldRow, query: string): boolean {
  const wanted = query.trim().toLowerCase();
  if (!wanted) return true;
  return (
    world.name.toLowerCase().includes(wanted) ||
    world.folder.toLowerCase().includes(wanted)
  );
}

export function playedLine(seconds: number | null): string | null {
  if (seconds === null) return null;
  if (seconds < SECONDS_PER_MINUTE) return "Played under a minute";
  return `${playedLabel(seconds)} played`;
}

export function backedUpLine(madeAtSeconds: number, now: Date): string {
  return `Backed up ${dayInSentence(new Date(madeAtSeconds * 1000), now)}`;
}

export function newestBackupOf(
  backups: Backup[],
  folder: string,
): Backup | null {
  return backups
    .filter((backup) => backup.folder === folder)
    .reduce<Backup | null>(
      (newest, backup) =>
        newest === null || backup.madeAt > newest.madeAt ? backup : newest,
      null,
    );
}
