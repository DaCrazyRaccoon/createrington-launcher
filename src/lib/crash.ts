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
      ? `Java refused the flag ${cause.flag}${exit}. Reset the flags to start without it.`
      : `Java refused the flags it was started with${exit}. Reset them to start without.`;
  }
  if (code === null) return "Minecraft was ended from outside.";
  return `Minecraft ended with exit code ${code}.`;
}

export function refusedFlags(cause: CrashCause | null): boolean {
  return cause?.kind === "bad-flag";
}
