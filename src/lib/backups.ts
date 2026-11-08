import { listen } from "@tauri-apps/api/event";
import type { AutoBackupSettings } from "./generated/AutoBackupSettings";
import type { BackingUp } from "./generated/BackingUp";
import type { BackupsMade } from "./generated/BackupsMade";
import type { LauncherValues } from "./generated/LauncherValues";

export type { AutoBackupSettings, BackupsMade };

const BACKING_UP_EVENT = "backing-up";

export const BACKUPS_NAME = "Back up worlds when the game closes";
export const BACKUPS_HINT =
  "Zips every world you played into the instance's backups folder";
export const KEPT_NAME = "Keep the last";
export const KEPT_HINT = "Older automatic backups of a world are deleted";

export function keptLabel(count: number): string {
  return count === 1 ? "1 backup" : `${count} backups`;
}

export function worldsLabel(count: number): string {
  return count === 1 ? "1 world" : `${count} worlds`;
}

export function backedUpText(made: BackupsMade, modpack: string): string {
  return `${worldsLabel(made.worlds)} of ${modpack}`;
}

function were(count: number): string {
  return count === 1 ? "was" : "were";
}

export function backupProblemText(made: BackupsMade, modpack: string): string {
  const problem = made.problem ?? "";
  if (made.worlds === 0 && made.failed === 0) {
    return `Worlds of ${modpack} were not backed up. ${problem}`.trim();
  }
  const lost = `${worldsLabel(made.failed)} ${were(made.failed)} not`;
  if (made.worlds === 0) {
    return `${worldsLabel(made.failed)} of ${modpack} ${were(made.failed)} not backed up. ${problem}`.trim();
  }
  return `${worldsLabel(made.worlds)} of ${modpack} ${were(made.worlds)} backed up, ${lost}. ${problem}`.trim();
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
