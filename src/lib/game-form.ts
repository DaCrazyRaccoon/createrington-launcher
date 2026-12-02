import { i18n } from "@lingui/core";
import type { Refusal } from "./draft";
import { isFailure } from "./failure";
import type { GameFailure } from "./game";
import { SIZE_NOT_WHOLE } from "./game-window";
import type { GameFailureKind } from "./generated/GameFailureKind";

export type TypedField =
  "extraFlags" | "environment" | "preLaunch" | "wrapper" | "postExit";

type TypedSwitch = `${TypedField}On`;

export type TypedValues = Record<TypedField, string> &
  Record<TypedSwitch, boolean>;

interface TypedSize {
  windowWidth: string;
  windowHeight: string;
}

type GameField = TypedField | "java" | "windowWidth";

type JvmExtras = Pick<
  TypedValues,
  "extraFlags" | "extraFlagsOn" | "environment" | "environmentOn"
>;

const FIELDS: Partial<Record<GameFailureKind, GameField>> = {
  flag: "extraFlags",
  environment: "environment",
  java: "java",
  "pre-launch": "preLaunch",
  wrapper: "wrapper",
  "post-exit": "postExit",
  "window-size": "windowWidth",
};

export function sizeRefusal(): Refusal<{ windowWidth: string }> {
  return { field: "windowWidth", message: i18n._(SIZE_NOT_WHOLE) };
}

export const NO_JVM_EXTRAS: JvmExtras = {
  extraFlags: "",
  extraFlagsOn: false,
  environment: "",
  environmentOn: false,
};

const SWITCHES: Record<TypedField, TypedSwitch> = {
  extraFlags: "extraFlagsOn",
  environment: "environmentOn",
  preLaunch: "preLaunchOn",
  wrapper: "wrapperOn",
  postExit: "postExitOn",
};

export function switchOf(field: TypedField): TypedSwitch {
  return SWITCHES[field];
}

export function sizePatchOf(
  typed: TypedSize | null,
  side: "width" | "height",
  value: string,
): TypedSize {
  return {
    windowWidth: side === "width" ? value : (typed?.windowWidth ?? ""),
    windowHeight: side === "height" ? value : (typed?.windowHeight ?? ""),
  };
}

export function gameFieldOf(error: unknown): GameField | null {
  if (!isFailure<GameFailure>(error)) return null;
  return FIELDS[error.kind] ?? null;
}

export function isJvmDefault(ownJava: boolean, extras: JvmExtras): boolean {
  return (
    !ownJava &&
    extras.extraFlags === "" &&
    !extras.extraFlagsOn &&
    extras.environment === "" &&
    !extras.environmentOn
  );
}
