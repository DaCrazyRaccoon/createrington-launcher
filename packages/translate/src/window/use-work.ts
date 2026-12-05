import { useCallback, useRef, useState } from "react";
import type { Work } from "../work";

export type Keep = (language: string, work: Work) => Promise<void>;

const NOTHING: Work = {};

export function reasonOf(error: unknown): string {
  const message = (error as { message?: unknown } | null)?.message;
  return typeof message === "string" ? message : "Something went wrong.";
}

/** The work of a language: what was kept, then what is typed. Every change is kept at once, one write at a time: a change made while a write runs waits for it, and only the latest one is written. */
export function useWork(language: string, kept: Work | null, keep: Keep) {
  const [typed, setTyped] = useState<Work | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const waiting = useRef<Work | null>(null);
  const writing = useRef(false);

  const write = useCallback(async () => {
    if (writing.current) return;
    writing.current = true;
    while (waiting.current !== null) {
      const work = waiting.current;
      waiting.current = null;
      await keep(language, work).then(
        () => setFailure(null),
        (error: unknown) => setFailure(reasonOf(error)),
      );
    }
    writing.current = false;
  }, [language, keep]);

  function change(next: Work) {
    setTyped(next);
    waiting.current = next;
    void write();
  }

  return { work: typed ?? kept ?? NOTHING, change, failure };
}
