import { t } from "@lingui/core/macro";
import type { CrashCause } from "./game";

export interface Crash {
  code: number | null;
  cause: CrashCause | null;
}

export function crashText({ code, cause }: Crash): string {
  if (cause?.kind === "out-of-memory") {
    return code === null
      ? t`Minecraft ran out of memory. Allocate more in Options.`
      : t`Minecraft ran out of memory (exit code ${code}). Allocate more in Options.`;
  }
  if (cause?.kind === "bad-flag") {
    const { flag } = cause;
    if (flag) {
      return code === null
        ? t`Java rejected the argument ${flag}. Disable arguments to start without them, or fix it in Options.`
        : t`Java rejected the argument ${flag} (exit code ${code}). Disable arguments to start without them, or fix it in Options.`;
    }
    return code === null
      ? t`Java rejected the arguments it was started with. Disable arguments to start without them, or fix them in Options.`
      : t`Java rejected the arguments it was started with (exit code ${code}). Disable arguments to start without them, or fix them in Options.`;
  }
  if (code === null) return t`Minecraft was stopped from outside.`;
  return t`Minecraft exited with code ${code}.`;
}

export function isFlagRefusal(cause: CrashCause | null): boolean {
  return cause?.kind === "bad-flag";
}
