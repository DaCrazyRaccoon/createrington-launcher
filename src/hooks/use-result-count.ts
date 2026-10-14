import { useEffect, useState } from "react";
import type { Narrowing } from "../lib/contents";

export interface ResultCount {
  total: number | null;
  loading: boolean;
}

interface Answer {
  draft: Narrowing;
  countWith: (narrowing: Narrowing) => Promise<number>;
  total: number | null;
}

const SETTLE_MS = 300;

export function useResultCount(
  open: boolean,
  draft: Narrowing,
  countWith: (narrowing: Narrowing) => Promise<number>,
): ResultCount {
  const [answer, setAnswer] = useState<Answer | null>(null);

  useEffect(() => {
    if (!open) return;
    let stale = false;
    const timer = setTimeout(() => {
      countWith(draft)
        .then((total) => {
          if (!stale) setAnswer({ draft, countWith, total });
        })
        .catch(() => {
          if (!stale) setAnswer({ draft, countWith, total: null });
        });
    }, SETTLE_MS);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  }, [open, draft, countWith]);

  const current =
    answer?.draft === draft && answer.countWith === countWith ? answer : null;
  return { total: current?.total ?? null, loading: current === null };
}
