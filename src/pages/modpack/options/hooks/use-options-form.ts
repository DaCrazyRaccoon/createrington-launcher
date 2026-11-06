import { useEffect, useRef, useState } from "react";
import { isFailure } from "@/lib/failure";
import type { GameFailure } from "@/lib/game";
import {
  parseSize,
  sizeFields,
  SIZE_NOT_WHOLE,
  type WindowSize,
} from "@/lib/gameWindow";
import type { GameFailureKind } from "@/lib/generated/GameFailureKind";
import { flagsOffChange, launcherKeyOf } from "@/lib/jvm";
import {
  getOptions,
  saveOptions,
  type InstanceOptions,
  type LauncherValues,
  type OptionsChange,
} from "@/lib/settings";
import { showFailure } from "@/lib/toasts";
import {
  refusal,
  useDraft,
  type Draft,
  type Refusal,
  type Store,
} from "@/hooks/use-draft";

export type OptionsValues = {
  contentManagement: boolean;
  memoryOwn: boolean;
  customMb: number;
  javaOwn: boolean;
  java: string | null;
  flagsOwn: boolean;
  extraFlags: string;
  environmentOwn: boolean;
  environment: string;
  preLaunchOwn: boolean;
  preLaunch: string;
  wrapperOwn: boolean;
  wrapper: string;
  postExitOwn: boolean;
  postExit: string;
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
  | "memory"
  | "java"
  | "flags"
  | "environment"
  | "preLaunch"
  | "wrapper"
  | "postExit"
  | "window"
  | "fullscreen"
  | "backups"
  | "kept";

export interface OptionsForm {
  stored: InstanceOptions | null;
  draft: Draft<OptionsValues>;
  choose: (row: OverrideRow, own: boolean) => void;
  reset: () => void;
  turnFlagsOff: () => void;
}

const ROWS = {
  memory: ["memoryOwn", "customMb"],
  java: ["javaOwn", "java"],
  flags: ["flagsOwn", "extraFlags"],
  environment: ["environmentOwn", "environment"],
  preLaunch: ["preLaunchOwn", "preLaunch"],
  wrapper: ["wrapperOwn", "wrapper"],
  postExit: ["postExitOwn", "postExit"],
  window: ["windowOwn", "windowWidth", "windowHeight"],
  fullscreen: ["fullscreenOwn", "fullscreen"],
  backups: ["backupsOwn", "backupsOnExit"],
  kept: ["keptOwn", "backupsKept"],
} as const satisfies Record<
  OverrideRow,
  readonly [keyof OptionsValues, ...(keyof OptionsValues)[]]
>;

const NO_JAVA: Refusal<OptionsValues> = {
  field: "java",
  message: "Choose a Java, or switch back to Launcher",
};

const SIZE_REFUSED: Refusal<OptionsValues> = {
  field: "windowWidth",
  message: SIZE_NOT_WHOLE,
};

const FIELDS: Partial<Record<GameFailureKind, keyof OptionsValues>> = {
  flag: "extraFlags",
  environment: "environment",
  java: "java",
  "pre-launch": "preLaunch",
  wrapper: "wrapper",
  "post-exit": "postExit",
  "window-size": "windowWidth",
};

export function isJvmDefault(values: OptionsValues): boolean {
  return (
    !values.javaOwn &&
    !values.flagsOwn &&
    !values.environmentOwn &&
    values.extraFlags === "" &&
    values.environment === ""
  );
}

function valuesOf(stored: InstanceOptions, launcherMb: number): OptionsValues {
  const { java, extraFlags, extraFlagsOn, environment, environmentOn } =
    stored.jvm;
  return {
    contentManagement: stored.contentManagement,
    memoryOwn: stored.memory.customMb !== null,
    customMb: stored.memory.customMb ?? launcherMb,
    javaOwn: java.kind === "own",
    java: java.kind === "own" ? java.path : null,
    flagsOwn: extraFlagsOn,
    extraFlags,
    environmentOwn: environmentOn,
    environment,
    preLaunchOwn: stored.hooks.preLaunchOn,
    preLaunch: stored.hooks.preLaunch,
    wrapperOwn: stored.hooks.wrapperOn,
    wrapper: stored.hooks.wrapper,
    postExitOwn: stored.hooks.postExitOn,
    postExit: stored.hooks.postExit,
    windowOwn: stored.window.size !== null,
    windowWidth: sizeFields(stored.window.size).width,
    windowHeight: sizeFields(stored.window.size).height,
    fullscreenOwn: stored.window.fullscreen !== null,
    fullscreen: stored.window.fullscreen ?? stored.window.launcherFullscreen,
    backupsOwn: stored.backups.on !== null,
    backupsOnExit: stored.backups.on ?? stored.backups.launcherOn,
    keptOwn: stored.backups.kept !== null,
    backupsKept: stored.backups.kept ?? stored.backups.launcherKept.count,
  };
}

function ownSize(full: OptionsValues): WindowSize | null {
  return full.windowOwn ? parseSize(full.windowWidth, full.windowHeight) : null;
}

function changeOf(
  changes: Partial<OptionsValues>,
  full: OptionsValues,
): OptionsChange {
  const touched = (...fields: (keyof OptionsValues)[]) =>
    fields.some((field) => field in changes);
  const size = ownSize(full);
  return {
    contentManagement: changes.contentManagement,
    memory: !touched("memoryOwn", "customMb")
      ? undefined
      : full.memoryOwn
        ? { kind: "custom", memoryMb: full.customMb }
        : { kind: "launcher" },
    java: !touched("javaOwn", "java")
      ? undefined
      : full.javaOwn && full.java !== null
        ? { kind: "own", path: full.java }
        : { kind: "launcher" },
    extraFlags: changes.extraFlags,
    extraFlagsOn: touched("flagsOwn") ? full.flagsOwn : undefined,
    environment: changes.environment,
    environmentOn: touched("environmentOwn") ? full.environmentOwn : undefined,
    preLaunch: changes.preLaunch,
    preLaunchOn: touched("preLaunchOwn") ? full.preLaunchOwn : undefined,
    wrapper: changes.wrapper,
    wrapperOn: touched("wrapperOwn") ? full.wrapperOwn : undefined,
    postExit: changes.postExit,
    postExitOn: touched("postExitOwn") ? full.postExitOwn : undefined,
    windowSize: !touched("windowOwn", "windowWidth", "windowHeight")
      ? undefined
      : size
        ? { kind: "custom", ...size }
        : { kind: "launcher" },
    fullscreen: !touched("fullscreenOwn", "fullscreen")
      ? undefined
      : full.fullscreenOwn
        ? { kind: "custom", on: full.fullscreen }
        : { kind: "launcher" },
    backupsOnExit: !touched("backupsOwn", "backupsOnExit")
      ? undefined
      : full.backupsOwn
        ? { kind: "custom", on: full.backupsOnExit }
        : { kind: "launcher" },
    backupsKept: !touched("keptOwn", "backupsKept")
      ? undefined
      : full.keptOwn
        ? { kind: "custom", count: full.backupsKept }
        : { kind: "launcher" },
  };
}

function fieldOf(error: unknown): keyof OptionsValues | null {
  if (!isFailure<GameFailure>(error)) return null;
  return FIELDS[error.kind] ?? null;
}

export function useOptionsForm(
  instance: string,
  removals: number,
  launcher: LauncherValues | null,
): OptionsForm {
  const [stored, setStored] = useState<InstanceOptions | null>(null);
  const [shown, setShown] = useState(instance);
  const request = useRef(0);
  const launcherMb = launcher?.memory.launcherMb ?? null;
  const launcherKey = launcher ? launcherKeyOf(launcher) : null;

  if (instance !== shown) {
    setShown(instance);
    setStored(null);
  }

  useEffect(() => {
    const current = ++request.current;
    getOptions(instance)
      .then((loaded) => {
        if (current === request.current) setStored(loaded);
      })
      .catch(() => {
        if (current === request.current) setStored(null);
      });
  }, [instance, removals, launcherKey]);

  function save(change: OptionsChange): Promise<void> {
    const current = request.current;
    return saveOptions(instance, change).then((answer) => {
      if (current === request.current) setStored(answer);
    });
  }

  const saved =
    stored && valuesOf(stored, launcherMb ?? stored.memory.launcherMb);

  const store: Store<OptionsValues> = (changes) => {
    if (!saved) return Promise.resolve();
    const full = { ...saved, ...changes };
    if (full.javaOwn && full.java === null) {
      return Promise.reject(NO_JAVA);
    }
    if (full.windowOwn && ownSize(full) === null) {
      return Promise.reject(SIZE_REFUSED);
    }
    return save(changeOf(changes, full)).catch((error: unknown) => {
      throw refusal<OptionsValues>(fieldOf(error), error);
    });
  };

  const draft = useDraft(saved, `${instance}:${removals}`, store);

  return {
    stored,
    draft,
    choose(row, own) {
      const [ownField, ...valueFields] = ROWS[row];
      const dropped = Object.fromEntries(
        valueFields.map((field) => [field, undefined]),
      );
      draft.change(
        own ? { [ownField]: true } : { [ownField]: false, ...dropped },
      );
    },
    reset() {
      draft.change({
        javaOwn: false,
        java: undefined,
        flagsOwn: false,
        extraFlags: "",
        environmentOwn: false,
        environment: "",
      });
    },
    turnFlagsOff() {
      if (!stored) return;
      save(flagsOffChange(stored.jvm)).catch(showFailure);
    },
  };
}
