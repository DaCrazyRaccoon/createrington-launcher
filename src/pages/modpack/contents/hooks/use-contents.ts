import { useEffect, useMemo, useState } from "react";
import { getContents, twinKeys, type ContentItem } from "@/lib/contents";
import type { MainAction } from "@/hooks/use-main-action";

export interface Contents {
  items: ContentItem[];
  twins: ReadonlySet<string>;
  loading: boolean;
  failed: boolean;
  stale: boolean;
  retry: () => void;
  reload: () => void;
}

interface Loaded {
  items: ContentItem[];
  round: number;
}

export function useContents(
  instance: string,
  active: boolean,
  action: Pick<MainAction, "installed" | "busy" | "playing" | "removals">,
): Contents {
  const [loaded, setLoaded] = useState<Loaded | null>(null);
  const [round, setRound] = useState(0);
  const [attempt, setAttempt] = useState(0);
  const [failedRound, setFailedRound] = useState<number | null>(null);
  const [listed, setListed] = useState(instance);

  if (instance !== listed) {
    setListed(instance);
    setLoaded(null);
    setFailedRound(null);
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
    if (!active) return;
    if (loaded?.round === round || failedRound === round) return;

    let stale = false;
    getContents(instance, false)
      .then((answer) => {
        if (stale) return;
        setLoaded({ items: answer.items, round });
        if (!answer.stale) return;
        return getContents(instance, true).then((refreshed) => {
          if (stale) return;
          setLoaded({ items: refreshed.items, round });
        });
      })
      .catch(() => {
        if (stale) return;
        setFailedRound((failed) => (failed === null ? round : failed));
      });
    return () => {
      stale = true;
    };
  }, [instance, active, round, attempt, loaded, failedRound]);

  const failedNow = failedRound === round;
  const twins = useMemo(() => twinKeys(loaded?.items ?? []), [loaded]);

  return {
    items: loaded?.items ?? [],
    twins,
    loading: loaded === null && !failedNow,
    failed: loaded === null && failedNow,
    stale: loaded !== null && loaded.round !== round && failedNow,
    retry() {
      setFailedRound(null);
      setAttempt(attempt + 1);
    },
    reload() {
      setFailedRound(null);
      setRound((current) => current + 1);
    },
  };
}
