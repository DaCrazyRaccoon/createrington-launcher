import type { MessageDescriptor } from "@lingui/core";
import { msg, t } from "@lingui/core/macro";
import type { TypedField } from "./game-form";
import type { Hook } from "./generated/Hook";
import type { HookFailure } from "./generated/HookFailure";
import type { HookSettings } from "./generated/HookSettings";
import type { LauncherHooks } from "./generated/LauncherHooks";

export type { Hook, HookFailure, HookSettings, LauncherHooks };

export interface HookRow {
  hook: Hook;
  name: MessageDescriptor;
  hint: MessageDescriptor;
  example: string;
}

export const HOOK_ROWS: HookRow[] = [
  {
    hook: "pre-launch",
    name: msg`Pre-launch command`,
    hint: msg`Runs before the game starts. A failure cancels the launch`,
    example: 'git -C "$INST_DIR/saves" pull',
  },
  {
    hook: "wrapper",
    name: msg`Wrapper command`,
    hint: msg`Command the game is started through`,
    example: "gamemoderun",
  },
  {
    hook: "post-exit",
    name: msg`Post-exit command`,
    hint: msg`Runs after the game closes`,
    example: 'git -C "$INST_DIR/saves" commit -am "$INST_NAME"',
  },
];

export const HOOK_KEYS = {
  "pre-launch": { field: "preLaunch", launcher: "launcherPreLaunch" },
  wrapper: { field: "wrapper", launcher: "launcherWrapper" },
  "post-exit": { field: "postExit", launcher: "launcherPostExit" },
} as const satisfies Record<
  Hook,
  { field: TypedField; launcher: keyof HookSettings }
>;

export const HOOK_VARIABLES: { name: string; meaning: MessageDescriptor }[] = [
  { name: "$INST_NAME", meaning: msg`Instance name` },
  { name: "$INST_ID", meaning: msg`Folder name` },
  {
    name: "$INST_DIR",
    meaning: msg`Full path of the folder, also $INST_MC_DIR`,
  },
  { name: "$INST_JAVA", meaning: msg`Java that runs the game` },
  { name: "$INST_JAVA_ARGS", meaning: msg`Memory and Java arguments` },
];

export function hookFailureTitle(failure: HookFailure): string {
  switch (failure.hook) {
    case "pre-launch":
      return t`The pre-launch command failed`;
    case "wrapper":
      return t`The wrapper command failed`;
    case "post-exit":
      return t`The post-exit command failed`;
  }
}

export function hookFailureText(failure: HookFailure): string {
  const { problem } = failure;
  switch (failure.hook) {
    case "pre-launch":
      return t`${problem} The game was not started.`;
    case "post-exit":
      return t`${problem} The game ended normally.`;
    case "wrapper":
      return problem;
  }
}

export function hooksKey(hooks: LauncherHooks): string {
  return [
    hooks.preLaunchOn ? hooks.preLaunch : "",
    hooks.wrapperOn ? hooks.wrapper : "",
    hooks.postExitOn ? hooks.postExit : "",
  ].join("\n");
}
