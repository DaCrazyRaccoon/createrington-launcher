import { useCallback, useEffect, useRef, useState } from "react";
import type { Work } from "../work";

export type Keep = (language: string, work: Work) => Promise<void>;

const KEEP_MS = 300;
const NOTHING: Work = {};

export function reasonOf(error: unknown): string {
  const message = (error as { message?: unknown } | null)?.message;
  return typeof message === "string" ? message : "Something went wrong.";
}

/** The work of a language: what was kept, then what is typed, which is kept again a moment after the last key and when the window goes. */
export function useWork(language: string, kept: Work | null, keep: Keep) {
  const [typed, setTyped] = useState<Work | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const waiting = useRef<{
    work: Work;
    timer: ReturnType<typeof setTimeout>;
  } | null>(null);
  const writing = useRef(Promise.resolve());

  const write = useCallback(() => {
    const pending = waiting.current;
    if (!pending) return;
    clearTimeout(pending.timer);
    waiting.current = null;
    writing.current = writing.current
      .then(() => keep(language, pending.work))
      .then(
        () => setFailure(null),
        (error: unknown) => setFailure(reasonOf(error)),
      );
  }, [language, keep]);

  useEffect(() => {
    window.addEventListener("pagehide", write);
    return () => {
      window.removeEventListener("pagehide", write);
      write();
    };
  }, [write]);

  function change(next: Work) {
    setTyped(next);
    if (waiting.current) clearTimeout(waiting.current.timer);
    waiting.current = { work: next, timer: setTimeout(write, KEEP_MS) };
  }

  return { work: typed ?? kept ?? NOTHING, change, failure };
}
