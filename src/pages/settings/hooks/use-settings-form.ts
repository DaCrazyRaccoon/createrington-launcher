import { useEffect, useState } from "react";
import {
  clearCurseforgeKey,
  getCurseforgeKeyStatus,
  setCurseforgeKey,
  type KeyStatus,
} from "@/lib/curseforge";
import { isFailure } from "@/lib/failure";
import type { GameFailure } from "@/lib/game";
import {
  GAMES_OWN_SIZE,
  isGamesOwnSize,
  parseSize,
  sizeFields,
  SIZE_NOT_WHOLE,
  type WhilePlaying,
} from "@/lib/gameWindow";
import type { GameFailureKind } from "@/lib/generated/GameFailureKind";
import {
  getLauncherSettings,
  resetLauncherSettings,
  saveLauncherSettings,
  type ContentSite,
  type LauncherChange,
  type LauncherUpdates,
  type LauncherValues,
  type ReduceMotion,
  type ReleaseLevel,
  type StartPage,
} from "@/lib/settings";
import type { Theme } from "@/lib/theme";
import {
  refusal,
  useDraft,
  type Draft,
  type Refusal,
  type Store,
} from "@/hooks/use-draft";

export type SettingsValues = {
  memoryMb: number;
  java: string | null;
  extraFlags: string;
  extraFlagsOn: boolean;
  environment: string;
  environmentOn: boolean;
  preLaunch: string;
  preLaunchOn: boolean;
  wrapper: string;
  wrapperOn: boolean;
  postExit: string;
  postExitOn: boolean;
  windowWidth: string;
  windowHeight: string;
  fullscreen: boolean;
  whilePlaying: WhilePlaying;
  backAfterGame: boolean;
  backupsOnExit: boolean;
  backupsKept: number;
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
  curseforgeShown: boolean;
  modrinthShown: boolean;
  defaultSite: ContentSite;
  updateReleases: ReleaseLevel;
  contentUpdatesOnStart: boolean;
  launcherUpdates: LauncherUpdates;
  releaseNotesShown: boolean;
  finishedNotifications: boolean;
  updateNotifications: boolean;
  crashNotifications: boolean;
  failureNotifications: boolean;
  desktopNotifications: boolean;
  systemWindowFrame: boolean;
  verboseLogging: boolean;
  interfaceScale: number;
  reduceMotion: ReduceMotion;
  theme: Theme;
};

export interface SettingsForm {
  stored: LauncherValues | null;
  keyStatus: KeyStatus | null;
  draft: Draft<SettingsValues>;
  reset: () => Promise<void>;
}

const SCOPE = "launcher";

const FIELDS: Partial<Record<GameFailureKind, keyof SettingsValues>> = {
  flag: "extraFlags",
  environment: "environment",
  java: "java",
  "pre-launch": "preLaunch",
  wrapper: "wrapper",
  "post-exit": "postExit",
  "window-size": "windowWidth",
  "sites-hidden": "curseforgeShown",
};

const SIZE_REFUSED: Refusal<SettingsValues> = {
  field: "windowWidth",
  message: SIZE_NOT_WHOLE,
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
  const size = sizeFields(
    (stored.windowSizeOn && stored.windowSize) || GAMES_OWN_SIZE,
  );
  return {
    memoryMb: stored.memory.launcherMb,
    java: java.kind === "own" ? java.path : null,
    extraFlags,
    extraFlagsOn,
    environment,
    environmentOn,
    preLaunch: stored.hooks.preLaunch,
    preLaunchOn: stored.hooks.preLaunchOn,
    wrapper: stored.hooks.wrapper,
    wrapperOn: stored.hooks.wrapperOn,
    postExit: stored.hooks.postExit,
    postExitOn: stored.hooks.postExitOn,
    windowWidth: size.width,
    windowHeight: size.height,
    fullscreen: stored.fullscreen,
    whilePlaying: stored.whilePlaying,
    backAfterGame: stored.backAfterGame,
    backupsOnExit: stored.backupsOnExit,
    backupsKept: stored.backupsKept.count,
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
    curseforgeShown: stored.curseforgeShown,
    modrinthShown: stored.modrinthShown,
    defaultSite: stored.defaultSite,
    updateReleases: stored.updateReleases,
    contentUpdatesOnStart: stored.contentUpdatesOnStart,
    launcherUpdates: stored.launcherUpdates,
    releaseNotesShown: stored.releaseNotesShown,
    finishedNotifications: stored.finishedNotifications,
    updateNotifications: stored.updateNotifications,
    crashNotifications: stored.crashNotifications,
    failureNotifications: stored.failureNotifications,
    desktopNotifications: stored.desktopNotifications,
    systemWindowFrame: stored.systemWindowFrame,
    verboseLogging: stored.verboseLogging,
    interfaceScale: stored.interfaceScale.percent,
    reduceMotion: stored.reduceMotion,
    theme: stored.theme,
  };
}

function changeOf(
  changes: Partial<Omit<SettingsValues, "curseforgeKey">>,
  stored: SettingsValues,
): LauncherChange {
  const { java, windowWidth, windowHeight, ...launcher } = changes;
  const sized = windowWidth !== undefined || windowHeight !== undefined;
  const size = sized
    ? parseSize(
        windowWidth ?? stored.windowWidth,
        windowHeight ?? stored.windowHeight,
      )
    : null;
  if (sized && size === null) throw SIZE_REFUSED;
  return {
    ...launcher,
    java:
      java === undefined
        ? undefined
        : java === null
          ? { kind: "launcher" }
          : { kind: "own", path: java },
    windowSize: size ?? undefined,
    windowSizeOn: size ? !isGamesOwnSize(size) : undefined,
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

  const values = stored && keyStatus ? valuesOf(stored, keyStatus) : null;

  const store: Store<SettingsValues> = async (changes, settled) => {
    if (!values) return;
    const { curseforgeKey, ...launcher } = changes;
    const change =
      Object.keys(launcher).length > 0 && changeOf(launcher, values);
    if (typeof curseforgeKey === "string") {
      const status = await storeKey(curseforgeKey).catch((error: unknown) => {
        throw refusal<SettingsValues>("curseforgeKey", error);
      });
      setKeyStatus(status);
      settled(["curseforgeKey"]);
    }
    if (change) {
      const saved = await saveLauncherSettings(change).catch(
        (error: unknown) => {
          throw refusal<SettingsValues>(fieldOf(error), error);
        },
      );
      setStored(saved);
    }
  };

  const draft = useDraft(values, SCOPE, store);

  return {
    stored,
    keyStatus,
    draft,
    reset: async () => {
      const values = await resetLauncherSettings();
      draft.revert();
      setStored(values);
    },
  };
}
