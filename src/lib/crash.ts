import type { CrashCause } from "./game";

export interface Crash {
  code: number | null;
  cause: CrashCause | null;
}

export function crashText({ code, cause }: Crash): string {
  const exit = code === null ? "" : ` (exit code ${code})`;
  if (cause?.kind === "out-of-memory") {
    return `Minecraft ran out of memory${exit}. Allocate more in Options.`;
  }
  if (cause?.kind === "bad-flag") {
    return cause.flag
      ? `Java rejected the argument ${cause.flag}${exit}. Disable arguments to start without them, or fix it in Options.`
      : `Java rejected the arguments it was started with${exit}. Disable arguments to start without them, or fix them in Options.`;
  }
  if (code === null) return "Minecraft was stopped from outside.";
  return `Minecraft exited with code ${code}.`;
}

export function isFlagRefusal(cause: CrashCause | null): boolean {
  return cause?.kind === "bad-flag";
}
