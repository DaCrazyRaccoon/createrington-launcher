import type { CrashCause } from "./game";

export interface Crash {
  code: number | null;
  cause: CrashCause | null;
}

export function crashText({ code, cause }: Crash): string {
  const exit = code === null ? "" : ` (exit code ${code})`;
  if (cause === "out-of-memory") {
    return `Minecraft ran out of memory${exit}. You can give it more in Settings.`;
  }
  if (code === null) return "Minecraft was ended from outside.";
  return `Minecraft ended with exit code ${code}.`;
}
