import { useEffect, useState } from "react";
import { getContents, type ContentItem } from "../lib/contents";
import type { MainAction } from "./use-main-action";

export interface Contents {
  items: ContentItem[];
  loading: boolean;
  failed: boolean;
  retry: () => void;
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
    getContents(instance)
      .then((items) => {
        if (stale) return;
        setLoaded({ items, round });
      })
      .catch(() => {
        if (stale) return;
        setFailedRound(round);
      });
    return () => {
      stale = true;
    };
  }, [instance, active, round, attempt, loaded, failedRound]);

  const failed = loaded === null && failedRound === round;

  return {
    items: loaded?.items ?? [],
    loading: loaded === null && !failed,
    failed,
    retry() {
      setFailedRound(null);
      setAttempt(attempt + 1);
    },
  };
}
