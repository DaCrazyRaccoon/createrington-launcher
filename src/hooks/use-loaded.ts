import { useCallback, useEffect, useRef, useState } from "react";
import { useLatest } from "@/hooks/use-latest";

export interface Loaded<T> {
  value: T | null;
  failed: boolean;
  error: unknown;
  retry: () => void;
  reload: () => Promise<void>;
  change: (update: (now: T) => T) => void;
}

export interface LoadedOptions<T> {
  key?: unknown;
  active?: boolean;
  reloadOn?: readonly unknown[];
  onLoaded?: (value: T) => void;
}

interface Refused {
  error: unknown;
}

interface Waiter {
  after: number;
  done: () => void;
}

const NOTHING: readonly unknown[] = [];

function hasSameItems(one: readonly unknown[], other: readonly unknown[]) {
  return (
    one.length === other.length &&
    one.every((item, index) => Object.is(item, other[index]))
  );
}

export function useLoaded<T>(
  ask: () => Promise<T>,
  { key, active = true, reloadOn = NOTHING, onLoaded }: LoadedOptions<T> = {},
): Loaded<T> {
  const [value, setValue] = useState<T | null>(null);
  const [refused, setRefused] = useState<Refused | null>(null);
  const [round, setRound] = useState(0);
  const asking = useLatest(ask);
  const loaded = useLatest(onLoaded);
  const latestRound = useLatest(round);
  const waiting = useRef<Waiter[]>([]);

  const [seenKey, setSeenKey] = useState(key);
  if (!Object.is(key, seenKey)) {
    setSeenKey(key);
    setValue(null);
    setRefused(null);
  }
  const [seenReloadOn, setSeenReloadOn] = useState(reloadOn);
  if (!hasSameItems(reloadOn, seenReloadOn)) {
    setSeenReloadOn(reloadOn);
    setRound(round + 1);
  }

  useEffect(() => {
    if (!active) return;
    let stale = false;
    const settle = () => {
      const answered = waiting.current.filter((one) => one.after < round);
      waiting.current = waiting.current.filter((one) => one.after >= round);
      answered.forEach((one) => one.done());
    };
    asking.current().then(
      (answer) => {
        if (stale) return;
        setValue(() => answer);
        setRefused(null);
        loaded.current?.(answer);
        settle();
      },
      (error: unknown) => {
        if (stale) return;
        setRefused({ error });
        settle();
      },
    );
    return () => {
      stale = true;
    };
  }, [key, active, round, asking, loaded]);

  const retry = useCallback(() => {
    setRefused(null);
    setRound((now) => now + 1);
  }, []);

  const reload = useCallback(
    () =>
      new Promise<void>((done) => {
        waiting.current.push({ after: latestRound.current, done });
        setRound((now) => now + 1);
      }),
    [latestRound],
  );

  const change = useCallback(
    (update: (now: T) => T) =>
      setValue((now) => (now === null ? now : update(now))),
    [],
  );

  return {
    value,
    failed: refused !== null,
    error: refused?.error ?? null,
    retry,
    reload,
    change,
  };
}
