import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  getRemovePlan,
  pathKey,
  removeContent,
  switchContent,
  updateContent,
  type ContentItem,
  type ContentUpdate,
  type RemovePlan,
} from "../lib/contents";
import { isFailure } from "../lib/failure";
import type { Contents } from "./use-contents";

export interface Deletion {
  item: ContentItem;
  plan: RemovePlan;
  chosen: ReadonlySet<string>;
}

export type ChosenFile = Pick<ContentUpdate, "source" | "fileId">;

export interface ContentActions {
  switched: ReadonlyMap<string, boolean>;
  updating: ReadonlySet<string>;
  failure: string | null;
  deletion: Deletion | null;
  track: <T>(operation: Promise<T>) => Promise<T>;
  reportFailure: (message: string) => void;
  switchOn: (item: ContentItem, enabled: boolean) => void;
  update: (item: ContentItem, update: ChosenFile) => void;
  askDelete: (item: ContentItem) => void;
  toggleChosen: (path: string) => void;
  cancelDelete: () => void;
  confirmDelete: () => void;
  dismissFailure: () => void;
}

interface Flip {
  enabled: boolean;
  turn: number;
  settled: ContentItem[] | null;
}

type Flips = ReadonlyMap<string, Flip>;
type Updates = ReadonlyMap<string, ContentItem[] | null>;

const UNKNOWN_FAILURE = "The change could not be made.";
const NO_FLIPS: Flips = new Map();
const NO_UPDATES: Updates = new Map();

function isPending(settled: ContentItem[] | null, items: ContentItem[]) {
  return settled === null || settled === items;
}

export function useContentActions(
  instance: string,
  contents: Contents,
  onDownloadStart: () => void,
): ContentActions {
  const [flips, setFlips] = useState(NO_FLIPS);
  const [updates, setUpdates] = useState(NO_UPDATES);
  const [failure, setFailure] = useState<string | null>(null);
  const [deletion, setDeletion] = useState<Deletion | null>(null);
  const [shown, setShown] = useState(instance);
  const latest = useRef({ instance, contents, onDownloadStart });
  const plans = useRef(0);
  const turns = useRef(0);

  if (instance !== shown) {
    setShown(instance);
    setFlips(NO_FLIPS);
    setUpdates(NO_UPDATES);
    setFailure(null);
    setDeletion(null);
  }

  useEffect(() => {
    latest.current = { instance, contents, onDownloadStart };
  });

  const fail = useCallback((error: unknown) => {
    setFailure(isFailure(error) ? error.message : UNKNOWN_FAILURE);
  }, []);

  const track = useCallback(
    <T>(operation: Promise<T>): Promise<T> => {
      const of = instance;
      return operation.then((result) => {
        if (latest.current.instance === of) latest.current.contents.reload();
        return result;
      });
    },
    [instance],
  );

  const switchOn = useCallback(
    (item: ContentItem, enabled: boolean) => {
      const of = instance;
      const key = pathKey(item.path);
      const turn = ++turns.current;
      const items = latest.current.contents.items;
      const settle = (settled: ContentItem[] | null, kept: boolean) =>
        setFlips((now) => {
          const flip = now.get(key);
          if (flip?.turn !== turn) return now;
          const next = new Map(now);
          if (kept) next.set(key, { ...flip, settled });
          else next.delete(key);
          return next;
        });
      setFailure(null);
      setFlips((now) => {
        const next = new Map<string, Flip>();
        for (const [path, flip] of now) {
          if (isPending(flip.settled, items)) next.set(path, flip);
        }
        return next.set(key, { enabled, turn, settled: null });
      });
      track(switchContent(instance, item.path, enabled))
        .then(() => {
          if (latest.current.instance !== of) return;
          settle(latest.current.contents.items, true);
        })
        .catch((error: unknown) => {
          if (latest.current.instance !== of) return;
          settle(null, false);
          fail(error);
        });
    },
    [instance, track, fail],
  );

  const update = useCallback(
    (item: ContentItem, update: ChosenFile) => {
      const of = instance;
      const key = pathKey(item.path);
      const items = latest.current.contents.items;
      const settle = (settled: ContentItem[] | null, kept: boolean) =>
        setUpdates((now) => {
          if (!now.has(key)) return now;
          const next = new Map(now);
          if (kept) next.set(key, settled);
          else next.delete(key);
          return next;
        });
      setFailure(null);
      setUpdates((now) => {
        const next = new Map<string, ContentItem[] | null>();
        for (const [path, settled] of now) {
          if (isPending(settled, items)) next.set(path, settled);
        }
        return next.set(key, null);
      });
      latest.current.onDownloadStart();
      track(updateContent(instance, update.source, update.fileId))
        .then(() => {
          if (latest.current.instance !== of) return;
          settle(latest.current.contents.items, true);
        })
        .catch((error: unknown) => {
          if (latest.current.instance !== of) return;
          settle(null, false);
          if (isFailure(error) && error.kind === "cancelled") return;
          fail(error);
        });
    },
    [instance, track, fail],
  );

  const askDelete = useCallback(
    (item: ContentItem) => {
      const of = instance;
      const request = ++plans.current;
      setFailure(null);
      getRemovePlan(instance, item.path)
        .then((plan) => {
          if (plans.current !== request || latest.current.instance !== of) {
            return;
          }
          setDeletion({ item, plan, chosen: new Set(plan.onlyNeeded) });
        })
        .catch((error: unknown) => {
          if (plans.current !== request || latest.current.instance !== of) {
            return;
          }
          fail(error);
        });
    },
    [instance, fail],
  );

  const toggleChosen = useCallback((path: string) => {
    setDeletion((now) => {
      if (!now) return now;
      const chosen = new Set(now.chosen);
      if (chosen.has(path)) chosen.delete(path);
      else chosen.add(path);
      return { ...now, chosen };
    });
  }, []);

  const cancelDelete = useCallback(() => {
    plans.current += 1;
    setDeletion(null);
  }, []);

  const confirmDelete = useCallback(() => {
    if (!deletion) return;
    const of = instance;
    setDeletion(null);
    setFailure(null);
    track(
      removeContent(instance, [deletion.item.path, ...deletion.chosen]),
    ).catch((error: unknown) => {
      if (latest.current.instance === of) fail(error);
    });
  }, [instance, deletion, track, fail]);

  const dismissFailure = useCallback(() => setFailure(null), []);
  const reportFailure = useCallback(
    (message: string) => setFailure(message),
    [],
  );

  const items = contents.items;
  const reloaded = !contents.failed && !contents.stale;

  const switched = useMemo(() => {
    const shown = new Map<string, boolean>();
    for (const [key, flip] of flips) {
      if (isPending(flip.settled, items)) shown.set(key, flip.enabled);
    }
    return shown;
  }, [flips, items]);

  const updating = useMemo(() => {
    const shown = new Set<string>();
    for (const [key, settled] of updates) {
      if (settled === null || (settled === items && reloaded)) shown.add(key);
    }
    return shown;
  }, [updates, items, reloaded]);

  return {
    switched,
    updating,
    failure,
    deletion,
    track,
    reportFailure,
    switchOn,
    update,
    askDelete,
    toggleChosen,
    cancelDelete,
    confirmDelete,
    dismissFailure,
  };
}
