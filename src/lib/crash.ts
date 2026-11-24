import type { CrashCause } from "./game";

export interface Crash {
  code: number | null;
  cause: CrashCause | null;
}

export function crashText({ code, cause }: Crash): string {
  const exit = code === null ? "" : ` (exit code ${code})`;
  if (cause?.kind === "out-of-memory") {
    return `Minecraft ran out of memory${exit}. You can give it more in Options.`;
  }
  if (cause?.kind === "bad-flag") {
    return cause.flag
      ? `Java refused the argument ${cause.flag}${exit}. Turn the arguments off to start without them, or fix it in Options.`
      : `Java refused the arguments it was started with${exit}. Turn them off to start without them, or fix them in Options.`;
  }
  if (code === null) return "Minecraft was ended from outside.";
  return `Minecraft ended with exit code ${code}.`;
}

export function isFlagRefusal(cause: CrashCause | null): boolean {
  return cause?.kind === "bad-flag";
}
