import { listen } from "@tauri-apps/api/event";
import type { AutoBackupSettings } from "./generated/AutoBackupSettings";
import type { BackingUp } from "./generated/BackingUp";
import type { BackupsMade } from "./generated/BackupsMade";
import type { LauncherValues } from "./generated/LauncherValues";

export type { AutoBackupSettings, BackupsMade };

const BACKING_UP_EVENT = "backing-up";

export const BACKUPS_NAME = "Back up worlds when the game closes";
export const BACKUPS_HINT =
  "Zips every world you played into the modpack's backups folder";
export const KEPT_NAME = "Keep the last";
export const KEPT_HINT =
  "Automatic backups per world. Older ones are deleted, backups you made yourself never";

export function keptLabel(count: number): string {
  return count === 1 ? "1 backup" : `${count} backups`;
}

export function worldsLabel(count: number): string {
  return count === 1 ? "1 world" : `${count} worlds`;
}

export function backedUpText(made: BackupsMade, modpack: string): string {
  return `${worldsLabel(made.worlds)} of ${modpack}`;
}

export function backupProblemText(made: BackupsMade, modpack: string): string {
  return `Worlds of ${modpack} were not backed up. ${made.problem ?? ""}`.trim();
}

export function backupsKey(
  launcher: Pick<LauncherValues, "backupsOnExit" | "backupsKept">,
): string {
  return [
    launcher.backupsOnExit ? "on" : "",
    String(launcher.backupsKept.count),
  ].join("\n");
}

export function onBackingUp(
  instance: string,
  listener: (worlds: number) => void,
): () => void {
  let stop: (() => void) | null = null;
  let gone = false;
  listen<BackingUp>(BACKING_UP_EVENT, (event) => {
    if (event.payload.instance === instance) listener(event.payload.worlds);
  })
    .then((unlisten) => {
      if (gone) unlisten();
      else stop = unlisten;
    })
    .catch(() => undefined);
  return () => {
    gone = true;
    stop?.();
  };
}
