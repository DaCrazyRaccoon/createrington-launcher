import { useCallback, useMemo, useRef, useState } from "react";
import { useLatest } from "@/hooks/use-latest";
import type { ContentRow } from "@/lib/contents";

export interface PendingTurn {
  settle: () => void;
  drop: () => void;
}

export interface PendingRows<T> {
  shown: ReadonlyMap<string, T>;
  start: (keys: string[], value: T) => PendingTurn;
}

interface Entry<T> {
  value: T;
  turn: number;
  settled: ContentRow[] | null;
}

type Entries<T> = ReadonlyMap<string, Entry<T>>;

const NONE: Entries<never> = new Map<string, never>();

function isPending(settled: ContentRow[] | null, items: ContentRow[]) {
  return settled === null || settled === items;
}

export function usePendingRows<T>(
  instance: string,
  items: ContentRow[],
  reloaded: boolean,
): PendingRows<T> {
  const [entries, setEntries] = useState<Entries<T>>(NONE);
  const [held, setHeld] = useState(instance);
  const listed = useLatest(items);
  const turns = useRef(0);

  if (instance !== held) {
    setHeld(instance);
    setEntries(NONE);
  }

  const start = useCallback(
    (keys: string[], value: T): PendingTurn => {
      const turn = ++turns.current;
      const before = listed.current;
      setEntries((now) => {
        const next = new Map<string, Entry<T>>();
        for (const [key, entry] of now) {
          if (isPending(entry.settled, before)) next.set(key, entry);
        }
        for (const key of keys) next.set(key, { value, turn, settled: null });
        return next;
      });
      const end = (settled: ContentRow[] | null) =>
        setEntries((now) => {
          const mine = keys.filter((key) => now.get(key)?.turn === turn);
          if (mine.length === 0) return now;
          const next = new Map(now);
          for (const key of mine) {
            if (settled === null) next.delete(key);
            else next.set(key, { value, turn, settled });
          }
          return next;
        });
      return {
        settle: () => end(listed.current),
        drop: () => end(null),
      };
    },
    [listed],
  );

  const shown = useMemo(() => {
    const rows = new Map<string, T>();
    for (const [key, entry] of entries) {
      if (entry.settled === null || (entry.settled === items && reloaded)) {
        rows.set(key, entry.value);
      }
    }
    return rows;
  }, [entries, items, reloaded]);

  return { shown, start };
}
