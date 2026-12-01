import { t } from "@lingui/core/macro";
import { failureText } from "./failure";

export type DraftValues = Record<string, string | number | boolean | null>;

export interface Refusal<T extends DraftValues> {
  field: keyof T | null;
  message: string;
}

export function refusal<T extends DraftValues>(
  field: keyof T | null,
  error: unknown,
): Refusal<T> {
  return {
    field,
    message: failureText(error, t`Could not save the settings.`),
  };
}

export function isRefusal<T extends DraftValues>(
  error: unknown,
): error is Refusal<T> {
  return (
    typeof error === "object" &&
    error !== null &&
    "field" in error &&
    "message" in error
  );
}

export function problemOf<T extends DraftValues>(
  refused: Refusal<T> | null,
  field: keyof T,
): string | null {
  return refused?.field === field ? refused.message : null;
}
