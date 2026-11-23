import type { Refusal } from "./draft";
import { isFailure } from "./failure";
import type { GameFailure } from "./game";
import { SIZE_NOT_WHOLE } from "./gameWindow";
import type { GameFailureKind } from "./generated/GameFailureKind";

export type GameField =
  | "extraFlags"
  | "environment"
  | "preLaunch"
  | "wrapper"
  | "postExit"
  | "java"
  | "windowWidth";

const FIELDS: Partial<Record<GameFailureKind, GameField>> = {
  flag: "extraFlags",
  environment: "environment",
  java: "java",
  "pre-launch": "preLaunch",
  wrapper: "wrapper",
  "post-exit": "postExit",
  "window-size": "windowWidth",
};

export const SIZE_REFUSED: Refusal<{ windowWidth: string }> = {
  field: "windowWidth",
  message: SIZE_NOT_WHOLE,
};

export function gameFieldOf(error: unknown): GameField | null {
  if (!isFailure<GameFailure>(error)) return null;
  return FIELDS[error.kind] ?? null;
}
