import { useEffect, useState } from "react";
import {
  clearCurseforgeKey,
  getCurseforgeKeyStatus,
  setCurseforgeKey,
  type KeyStatus,
} from "@/lib/curseforge";
import {
  getLauncherSettings,
  saveLauncherSettings,
  type LauncherChange,
  type LauncherValues,
} from "@/lib/settings";
import { refusal, useDraft, type Draft, type Store } from "@/hooks/use-draft";

export type SettingsValues = {
  memoryMb: number;
  discordPresence: boolean;
  parallelDownloads: number;
  curseforgeKey: string | null;
};

export interface SettingsForm {
  stored: LauncherValues | null;
  keyStatus: KeyStatus | null;
  draft: Draft<SettingsValues>;
}

const SCOPE = "launcher";

function valuesOf(stored: LauncherValues, key: KeyStatus): SettingsValues {
  return {
    memoryMb: stored.memory.launcherMb,
    discordPresence: stored.discordPresence,
    parallelDownloads: stored.parallelDownloads.count,
    curseforgeKey: key === "none" ? "" : null,
  };
}

function launcherChangeOf(changes: Partial<SettingsValues>): LauncherChange {
  return {
    memoryMb: changes.memoryMb,
    discordPresence: changes.discordPresence,
    parallelDownloads: changes.parallelDownloads,
  };
}

function storeKey(key: string): Promise<KeyStatus> {
  const typed = key.trim();
  return typed ? setCurseforgeKey(typed) : clearCurseforgeKey();
}

export function useSettingsForm(): SettingsForm {
  const [stored, setStored] = useState<LauncherValues | null>(null);
  const [keyStatus, setKeyStatus] = useState<KeyStatus | null>(null);

  useEffect(() => {
    let live = true;
    getLauncherSettings()
      .then((loaded) => {
        if (live) setStored(loaded);
      })
      .catch(() => undefined);
    getCurseforgeKeyStatus()
      .then((loaded) => {
        if (live) setKeyStatus(loaded);
      })
      .catch(() => {
        if (live) setKeyStatus("none");
      });
    return () => {
      live = false;
    };
  }, []);

  const store: Store<SettingsValues> = async (changes, settled) => {
    const { curseforgeKey, ...launcher } = changes;
    if (typeof curseforgeKey === "string") {
      const status = await storeKey(curseforgeKey).catch((error: unknown) => {
        throw refusal<SettingsValues>("curseforgeKey", error);
      });
      setKeyStatus(status);
      settled(["curseforgeKey"]);
    }
    if (Object.keys(launcher).length > 0) {
      setStored(await saveLauncherSettings(launcherChangeOf(launcher)));
    }
  };

  const values = stored && keyStatus ? valuesOf(stored, keyStatus) : null;

  return {
    stored,
    keyStatus,
    draft: useDraft(values, SCOPE, store),
  };
}
