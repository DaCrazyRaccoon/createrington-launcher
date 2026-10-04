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

const LINES: Record<LoadingStep, string> = {
  microsoft: "Signing in",
  "xbox-live": "Signing in",
  xsts: "Signing in",
  minecraft: "Signing in",
  profile: "Signing in",
  membership: "Checking your membership",
  modpack: "Checking the modpack",
};

export function loadingLine(step: LoadingStep): string {
  return LINES[step];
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
