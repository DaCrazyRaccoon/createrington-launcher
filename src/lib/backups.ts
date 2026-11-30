import { onEvent } from "./events";
import { counted } from "./format";
import type { AutoBackupSettings } from "./generated/AutoBackupSettings";
import type { BackingUp } from "./generated/BackingUp";
import type { BackupsMade } from "./generated/BackupsMade";
import type { LauncherValues } from "./generated/LauncherValues";

export type { AutoBackupSettings, BackupsMade };

export function keptLabel(count: number): string {
  return counted(count, "backup");
}

export function worldsLabel(count: number): string {
  return counted(count, "world");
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
    return `Could not back up the worlds of ${modpack}. ${problem}`.trim();
  }
  const lost = `${worldsLabel(made.failed)} ${were(made.failed)} not`;
  if (made.worlds === 0) {
    return `Could not back up ${worldsLabel(made.failed)} of ${modpack}. ${problem}`.trim();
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
  return onEvent<BackingUp>("backing-up", (told) => {
    if (told.instance === instance) listener(told.worlds);
  });
}
