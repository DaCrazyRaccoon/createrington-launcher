import { i18n, type MessageDescriptor } from "@lingui/core";
import { msg } from "@lingui/core/macro";
import type { SignInStep } from "./auth";

export type LoadingStep = SignInStep | "modpack";

const STEPS: LoadingStep[] = [
  "microsoft",
  "xbox-live",
  "xsts",
  "minecraft",
  "profile",
  "membership",
  "modpack",
];

const SIGNING_IN = msg`Signing in`;
const LOADING = msg`Loading resources`;

const LINES: Record<LoadingStep, MessageDescriptor> = {
  microsoft: SIGNING_IN,
  "xbox-live": SIGNING_IN,
  xsts: SIGNING_IN,
  minecraft: SIGNING_IN,
  profile: SIGNING_IN,
  membership: LOADING,
  modpack: LOADING,
};

export function loadingLine(step: LoadingStep): string {
  return i18n._(LINES[step]);
}

export function loadingPercent(step: LoadingStep): number {
  return Math.round(((STEPS.indexOf(step) + 1) / STEPS.length) * 100);
}

export function furthestStep(
  reached: SignInStep | null,
  next: SignInStep | null,
): SignInStep | null {
  if (!reached || !next) return next ?? reached;
  return STEPS.indexOf(next) > STEPS.indexOf(reached) ? next : reached;
}
