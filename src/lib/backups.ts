import { plural, t } from "@lingui/core/macro";
import { onEvent } from "./events";
import type { AutoBackupSettings } from "./generated/AutoBackupSettings";
import type { BackingUp } from "./generated/BackingUp";
import type { BackupsMade } from "./generated/BackupsMade";
import type { LauncherValues } from "./generated/LauncherValues";

export type { AutoBackupSettings, BackupsMade };

export function keptLabel(count: number): string {
  return plural(count, { one: "# backup", other: "# backups" });
}

export function worldsLabel(count: number): string {
  return plural(count, { one: "# world", other: "# worlds" });
}

export function backedUpText(made: BackupsMade, modpack: string): string {
  const { worlds } = made;
  return plural(worlds, {
    one: `# world of ${modpack}`,
    other: `# worlds of ${modpack}`,
  });
}

export function backupProblemText(made: BackupsMade, modpack: string): string {
  const problem = made.problem ?? "";
  const { worlds, failed } = made;
  if (worlds === 0 && failed === 0) {
    return t`Could not back up the worlds of ${modpack}. ${problem}`.trim();
  }
  if (worlds === 0) {
    return plural(failed, {
      one: `Could not back up # world of ${modpack}. ${problem}`,
      other: `Could not back up # worlds of ${modpack}. ${problem}`,
    }).trim();
  }
  return t`${plural(worlds, {
    one: `# world of ${modpack} was backed up`,
    other: `# worlds of ${modpack} were backed up`,
  })}, ${plural(failed, {
    one: "# world was not",
    other: "# worlds were not",
  })}. ${problem}`.trim();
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
