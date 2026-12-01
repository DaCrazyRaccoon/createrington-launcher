import { t } from "@lingui/core/macro";
import type { GameFailure } from "./generated/GameFailure";
import type { ShellFailure } from "./generated/ShellFailure";

export type FailureKind = (GameFailure | ShellFailure)["kind"];

export interface Failure<Kind extends string = string> {
  kind: Kind;
  message: string;
  retryAfter?: number;
}

const MS_PER_SECOND = 1000;
const SECONDS_PER_MINUTE = 60;

export function isFailure<T extends Failure>(error: unknown): error is T {
  return (
    typeof error === "object" &&
    error !== null &&
    "kind" in error &&
    "message" in error
  );
}

export function hasKind<Kind extends FailureKind>(
  error: unknown,
  kind: Kind,
): error is Failure<Kind> {
  return isFailure(error) && error.kind === kind;
}

export function failureText(error: unknown, fallback: string): string {
  return isFailure(error) ? error.message : fallback;
}

export function retryAtOf(error: unknown, now = Date.now()): number | null {
  if (!isFailure(error) || error.retryAfter === undefined) return null;
  return now + error.retryAfter * MS_PER_SECOND;
}

export function retryLabel(at: number | null, now: number): string {
  if (at === null || at <= now) return t`Try again`;
  const seconds = Math.ceil((at - now) / MS_PER_SECOND);
  if (seconds < SECONDS_PER_MINUTE) return t`Try again in ${seconds} s`;
  const minutes = Math.ceil(seconds / SECONDS_PER_MINUTE);
  return t`Try again in ${minutes} min`;
}
