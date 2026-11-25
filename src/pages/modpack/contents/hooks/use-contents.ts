import { useEffect, useMemo, useState } from "react";
import { getContents, twinKeys, type ContentRow } from "@/lib/contents";
import type { MainAction } from "@/hooks/use-main-action";

export interface Contents {
  items: ContentRow[];
  twins: ReadonlySet<string>;
  loading: boolean;
  failed: boolean;
  error: unknown;
  stale: boolean;
  retry: () => void;
  reload: () => void;
}

interface Refused {
  round: number;
  error: unknown;
}

interface Loaded {
  items: ContentRow[];
  round: number;
  outdated: boolean;
}

export function useContents(
  instance: string,
  active: boolean,
  action: Pick<MainAction, "installed" | "busy" | "playing" | "removals">,
): Contents {
  const [loaded, setLoaded] = useState<Loaded | null>(null);
  const [round, setRound] = useState(0);
  const [attempt, setAttempt] = useState(0);
  const [refused, setRefused] = useState<Refused | null>(null);
  const [listed, setListed] = useState(instance);

  if (instance !== listed) {
    setListed(instance);
    setLoaded(null);
    setRefused(null);
    setRound(round + 1);
  }

  const installedState = `${action.installed}|${action.removals}`;
  const working = action.busy && !action.playing;
  const [seenState, setSeenState] = useState(installedState);
  const [wasWorking, setWasWorking] = useState(working);
  if (working !== wasWorking) {
    setWasWorking(working);
    if (!working) {
      setSeenState(installedState);
      setRound(round + 1);
    }
  } else if (!working && installedState !== seenState) {
    setSeenState(installedState);
    setRound(round + 1);
  }

  useEffect(() => {
    if (!active || refused?.round === round) return;
    const held = loaded?.round === round ? loaded : null;
    if (held && !held.outdated) return;

    const refresh = held !== null;
    let stale = false;
    getContents(instance, refresh)
      .then((answer) => {
        if (stale) return;
        setLoaded({
          items: answer.items,
          round,
          outdated: !refresh && answer.stale,
        });
      })
      .catch((error: unknown) => {
        if (stale) return;
        setRefused((now) => now ?? { round, error });
      });
    return () => {
      stale = true;
    };
  }, [instance, active, round, attempt, loaded, refused]);

  const failedNow = refused?.round === round;
  const failed = loaded === null && failedNow;
  const twins = useMemo(() => twinKeys(loaded?.items ?? []), [loaded]);

  return {
    items: loaded?.items ?? [],
    twins,
    loading: loaded === null && !failedNow,
    failed,
    error: failed ? (refused?.error ?? null) : null,
    stale: loaded !== null && loaded.round !== round && failedNow,
    retry() {
      setRefused(null);
      setAttempt(attempt + 1);
    },
    reload() {
      setRefused(null);
      setRound((current) => current + 1);
    },
  };
}
