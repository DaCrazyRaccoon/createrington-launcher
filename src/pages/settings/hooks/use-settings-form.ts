import { useEffect, useState } from "react";
import {
  clearCurseforgeKey,
  getCurseforgeKeyStatus,
  setCurseforgeKey,
  type KeyStatus,
} from "@/lib/curseforge";
import { isFailure } from "@/lib/failure";
import type { GameFailure } from "@/lib/game";
import type { GameFailureKind } from "@/lib/generated/GameFailureKind";
import {
  getLauncherSettings,
  resetLauncherSettings,
  saveLauncherSettings,
  type LauncherChange,
  type LauncherValues,
  type ReduceMotion,
  type StartPage,
} from "@/lib/settings";
import type { Theme } from "@/lib/theme";
import { refusal, useDraft, type Draft, type Store } from "@/hooks/use-draft";

export type SettingsValues = {
  memoryMb: number;
  java: string | null;
  extraFlags: string;
  extraFlagsOn: boolean;
  environment: string;
  environmentOn: boolean;
  discordPresence: boolean;
  discordShowsModpack: boolean;
  discordShowsServer: boolean;
  parallelDownloads: number;
  curseforgeKey: string | null;
  startPage: StartPage;
  serversShown: boolean;
  savesShown: boolean;
  screenshotsShown: boolean;
  schematicsShown: boolean;
  createringtonPacksShown: boolean;
  releaseNotesShown: boolean;
  installNotifications: boolean;
  systemWindowFrame: boolean;
  interfaceScale: number;
  reduceMotion: ReduceMotion;
  theme: Theme;
};

export interface SettingsForm {
  stored: LauncherValues | null;
  keyStatus: KeyStatus | null;
  draft: Draft<SettingsValues>;
  apply: (change: LauncherChange) => Promise<void>;
  reset: () => Promise<void>;
}

const SCOPE = "launcher";

const FIELDS: Partial<Record<GameFailureKind, keyof SettingsValues>> = {
  flag: "extraFlags",
  environment: "environment",
  java: "java",
};

export function isJvmDefault(values: SettingsValues): boolean {
  return (
    values.java === null &&
    values.extraFlags === "" &&
    !values.extraFlagsOn &&
    values.environment === "" &&
    !values.environmentOn
  );
}

function valuesOf(stored: LauncherValues, key: KeyStatus): SettingsValues {
  const { java, extraFlags, extraFlagsOn, environment, environmentOn } =
    stored.jvm;
  return {
    memoryMb: stored.memory.launcherMb,
    java: java.kind === "own" ? java.path : null,
    extraFlags,
    extraFlagsOn,
    environment,
    environmentOn,
    discordPresence: stored.discordPresence,
    discordShowsModpack: stored.discordShowsModpack,
    discordShowsServer: stored.discordShowsServer,
    parallelDownloads: stored.parallelDownloads.count,
    curseforgeKey: key === "none" ? "" : null,
    startPage: stored.startPage,
    serversShown: stored.serversShown,
    savesShown: stored.savesShown,
    screenshotsShown: stored.screenshotsShown,
    schematicsShown: stored.schematicsShown,
    createringtonPacksShown: stored.createringtonPacksShown,
    releaseNotesShown: stored.releaseNotesShown,
    installNotifications: stored.installNotifications,
    systemWindowFrame: stored.systemWindowFrame,
    interfaceScale: stored.interfaceScale.percent,
    reduceMotion: stored.reduceMotion,
    theme: stored.theme,
  };
}

function changeOf(
  changes: Partial<Omit<SettingsValues, "curseforgeKey">>,
): LauncherChange {
  const { java, ...launcher } = changes;
  return {
    ...launcher,
    java:
      java === undefined
        ? undefined
        : java === null
          ? { kind: "launcher" }
          : { kind: "own", path: java },
  };
}

function fieldOf(error: unknown): keyof SettingsValues | null {
  if (!isFailure<GameFailure>(error)) return null;
  return FIELDS[error.kind] ?? null;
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

  const apply = (change: LauncherChange) =>
    saveLauncherSettings(change).then(setStored);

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
      await apply(changeOf(launcher)).catch((error: unknown) => {
        throw refusal<SettingsValues>(fieldOf(error), error);
      });
    }
  };

  const values = stored && keyStatus ? valuesOf(stored, keyStatus) : null;
  const draft = useDraft(values, SCOPE, store);

  return {
    stored,
    keyStatus,
    draft,
    apply,
    reset: async () => {
      const values = await resetLauncherSettings();
      draft.revert();
      setStored(values);
    },
  };
}
