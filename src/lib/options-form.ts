import { t } from "@lingui/core/macro";
import type { Refusal } from "./draft";
import {
  NO_JVM_EXTRAS,
  sizeRefusal,
  type TypedField,
  type TypedValues,
} from "./game-form";
import { parseSize, sizeFields, type WindowSize } from "./game-window";
import { choiceOf, type InstanceOptions, type OptionsChange } from "./settings";

export type OptionsValues = TypedValues & {
  contentManagement: boolean;
  memoryOwn: boolean;
  customMb: number;
  javaOwn: boolean;
  java: string | null;
  windowOwn: boolean;
  windowWidth: string;
  windowHeight: string;
  fullscreenOwn: boolean;
  fullscreen: boolean;
  backupsOwn: boolean;
  backupsOnExit: boolean;
  keptOwn: boolean;
  backupsKept: number;
};

export type OverrideRow =
  TypedField | "memory" | "java" | "window" | "fullscreen" | "backups" | "kept";

const ROWS: Record<
  OverrideRow,
  readonly [keyof OptionsValues, ...(keyof OptionsValues)[]]
> = {
  memory: ["memoryOwn", "customMb"],
  java: ["javaOwn", "java"],
  extraFlags: ["extraFlagsOn", "extraFlags"],
  environment: ["environmentOn", "environment"],
  preLaunch: ["preLaunchOn", "preLaunch"],
  wrapper: ["wrapperOn", "wrapper"],
  postExit: ["postExitOn", "postExit"],
  window: ["windowOwn", "windowWidth", "windowHeight"],
  fullscreen: ["fullscreenOwn", "fullscreen"],
  backups: ["backupsOwn", "backupsOnExit"],
  kept: ["keptOwn", "backupsKept"],
};

export const JVM_RESET: Partial<OptionsValues> = {
  javaOwn: false,
  java: undefined,
  ...NO_JVM_EXTRAS,
};

function ownSize(full: OptionsValues): WindowSize | null {
  return full.windowOwn ? parseSize(full.windowWidth, full.windowHeight) : null;
}

export function optionsValuesOf(
  stored: InstanceOptions,
  launcherMb: number,
): OptionsValues {
  const { java, extraFlags, extraFlagsOn, environment, environmentOn } =
    stored.jvm;
  const { preLaunch, preLaunchOn, wrapper, wrapperOn, postExit, postExitOn } =
    stored.hooks;
  const size = sizeFields(stored.window.size);
  return {
    contentManagement: stored.contentManagement,
    memoryOwn: stored.memory.customMb !== null,
    customMb: stored.memory.customMb ?? launcherMb,
    javaOwn: java.kind === "own",
    java: java.kind === "own" ? java.path : null,
    extraFlags,
    extraFlagsOn,
    environment,
    environmentOn,
    preLaunch,
    preLaunchOn,
    wrapper,
    wrapperOn,
    postExit,
    postExitOn,
    windowOwn: stored.window.size !== null,
    windowWidth: size.width,
    windowHeight: size.height,
    fullscreenOwn: stored.window.fullscreen !== null,
    fullscreen: stored.window.fullscreen ?? stored.window.launcherFullscreen,
    backupsOwn: stored.backups.on !== null,
    backupsOnExit: stored.backups.on ?? stored.backups.launcherOn,
    keptOwn: stored.backups.kept !== null,
    backupsKept: stored.backups.kept ?? stored.backups.launcherKept.count,
  };
}

export function optionsChangeOf(
  changes: Partial<OptionsValues>,
  full: OptionsValues,
): OptionsChange {
  const touched = (...fields: (keyof OptionsValues)[]) =>
    fields.some((field) => field in changes);
  return {
    contentManagement: changes.contentManagement,
    memory: touched("memoryOwn", "customMb")
      ? choiceOf(full.memoryOwn ? full.customMb : null)
      : undefined,
    java: touched("javaOwn", "java")
      ? choiceOf(full.javaOwn ? full.java : null)
      : undefined,
    extraFlags: changes.extraFlags,
    extraFlagsOn: changes.extraFlagsOn,
    environment: changes.environment,
    environmentOn: changes.environmentOn,
    preLaunch: changes.preLaunch,
    preLaunchOn: changes.preLaunchOn,
    wrapper: changes.wrapper,
    wrapperOn: changes.wrapperOn,
    postExit: changes.postExit,
    postExitOn: changes.postExitOn,
    windowSize: touched("windowOwn", "windowWidth", "windowHeight")
      ? choiceOf(ownSize(full))
      : undefined,
    fullscreen: touched("fullscreenOwn", "fullscreen")
      ? choiceOf(full.fullscreenOwn ? full.fullscreen : null)
      : undefined,
    backupsOnExit: touched("backupsOwn", "backupsOnExit")
      ? choiceOf(full.backupsOwn ? full.backupsOnExit : null)
      : undefined,
    backupsKept: touched("keptOwn", "backupsKept")
      ? choiceOf(full.keptOwn ? full.backupsKept : null)
      : undefined,
  };
}

export function optionsRefusalOf(
  full: OptionsValues,
): Refusal<OptionsValues> | null {
  if (full.javaOwn && full.java === null) {
    return {
      field: "java",
      message: t`Select Java or switch back to Launcher`,
    };
  }
  if (full.windowOwn && ownSize(full) === null) return sizeRefusal();
  return null;
}

export function rowChoiceOf(
  row: OverrideRow,
  own: boolean,
): Partial<OptionsValues> {
  const [ownField, ...valueFields] = ROWS[row];
  if (own) return { [ownField]: true };
  const dropped = Object.fromEntries(
    valueFields.map((field) => [field, undefined]),
  );
  return { [ownField]: false, ...dropped };
}
