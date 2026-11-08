import type { Hook } from "./generated/Hook";
import type { HookFailure } from "./generated/HookFailure";
import type { HookSettings } from "./generated/HookSettings";
import type { LauncherHooks } from "./generated/LauncherHooks";

export type { Hook, HookFailure, HookSettings, LauncherHooks };

export interface HookRow {
  hook: Hook;
  name: string;
  hint: string;
  example: string;
}

export const HOOK_ROWS: HookRow[] = [
  {
    hook: "pre-launch",
    name: "Pre-launch command",
    hint: "Runs before the game starts. The launch waits for it, and a failure cancels the launch",
    example: 'git -C "$INST_DIR/saves" pull',
  },
  {
    hook: "wrapper",
    name: "Wrapper command",
    hint: "The game is started through it: the wrapper, then Java with its arguments",
    example: "gamemoderun",
  },
  {
    hook: "post-exit",
    name: "Post-exit command",
    hint: "Runs once the game has closed",
    example: 'git -C "$INST_DIR/saves" commit -am "$INST_NAME"',
  },
];

export const HOOK_KEYS = {
  "pre-launch": {
    text: "preLaunch",
    on: "preLaunchOn",
    own: "preLaunchOwn",
    launcher: "launcherPreLaunch",
  },
  wrapper: {
    text: "wrapper",
    on: "wrapperOn",
    own: "wrapperOwn",
    launcher: "launcherWrapper",
  },
  "post-exit": {
    text: "postExit",
    on: "postExitOn",
    own: "postExitOwn",
    launcher: "launcherPostExit",
  },
} as const satisfies Record<
  Hook,
  { text: string; on: string; own: string; launcher: keyof HookSettings }
>;

export const HOOK_VARIABLES: { name: string; meaning: string }[] = [
  { name: "$INST_NAME", meaning: "The instance's name" },
  { name: "$INST_ID", meaning: "The name of its folder" },
  {
    name: "$INST_DIR",
    meaning: "The full path of its folder, also as $INST_MC_DIR",
  },
  { name: "$INST_JAVA", meaning: "The Java that starts the game" },
  { name: "$INST_JAVA_ARGS", meaning: "The memory and the Java arguments" },
];

const NAMES: Record<Hook, string> = {
  "pre-launch": "pre-launch command",
  wrapper: "wrapper command",
  "post-exit": "post-exit command",
};

const AFTERMATH: Record<Hook, string> = {
  "pre-launch": "The game was not started.",
  wrapper: "",
  "post-exit": "The game itself ended as usual.",
};

export function hookFailureTitle(failure: HookFailure): string {
  return `The ${NAMES[failure.hook]} failed`;
}

export function hookFailureText(failure: HookFailure): string {
  const aftermath = AFTERMATH[failure.hook];
  return aftermath ? `${failure.problem} ${aftermath}` : failure.problem;
}

export function hooksKey(hooks: LauncherHooks): string {
  return [
    hooks.preLaunchOn ? hooks.preLaunch : "",
    hooks.wrapperOn ? hooks.wrapper : "",
    hooks.postExitOn ? hooks.postExit : "",
  ].join("\n");
}
