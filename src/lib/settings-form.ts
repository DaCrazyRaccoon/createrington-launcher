import type { KeyStatus } from "./curseforge";
import { hasKind } from "./failure";
import { gameFieldOf, sizeRefusal, type TypedValues } from "./game-form";
import {
  GAMES_OWN_SIZE,
  isGamesOwnSize,
  parseSize,
  sizeFields,
} from "./game-window";
import { choiceOf, type LauncherChange, type LauncherValues } from "./settings";

type Reshaped =
  | "memory"
  | "jvm"
  | "hooks"
  | "windowSize"
  | "windowSizeOn"
  | "backupsKept"
  | "parallelDownloads"
  | "interfaceScale";

export type SettingsValues = Omit<LauncherValues, Reshaped> &
  TypedValues & {
    memoryMb: number;
    java: string | null;
    windowWidth: string;
    windowHeight: string;
    backupsKept: number;
    parallelDownloads: number;
    interfaceScale: number;
    curseforgeKey: string | null;
  };

export function settingsValuesOf(
  stored: LauncherValues,
  key: KeyStatus,
): SettingsValues {
  const {
    memory,
    jvm: { java, ...extras },
    hooks,
    windowSize,
    windowSizeOn,
    backupsKept,
    parallelDownloads,
    interfaceScale,
    ...plain
  } = stored;
  const size = sizeFields((windowSizeOn && windowSize) || GAMES_OWN_SIZE);
  return {
    ...plain,
    ...extras,
    ...hooks,
    memoryMb: memory.launcherMb,
    java: java.kind === "own" ? java.path : null,
    windowWidth: size.width,
    windowHeight: size.height,
    backupsKept: backupsKept.count,
    parallelDownloads: parallelDownloads.count,
    interfaceScale: interfaceScale.percent,
    curseforgeKey: key === "none" ? "" : null,
  };
}

export function launcherChangeOf(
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
  if (sized && size === null) throw sizeRefusal();
  return {
    ...launcher,
    java: java === undefined ? undefined : choiceOf(java),
    windowSize: size ?? undefined,
    windowSizeOn: size ? !isGamesOwnSize(size) : undefined,
  };
}

export function settingsFieldOf(error: unknown): keyof SettingsValues | null {
  return hasKind(error, "sites-hidden")
    ? "curseforgeShown"
    : gameFieldOf(error);
}
