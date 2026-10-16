import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  contentKey,
  getRemovePlan,
  planContentFile,
  removeContent,
  switchContent,
  updateContent,
  updateDownloadOf,
  type ContentItem,
  type ContentPlan,
  type ContentUpdate,
  type RemovePlan,
} from "@/lib/contents";
import { isFailure } from "@/lib/failure";
import type { Contents } from "@/pages/modpack/contents/hooks/use-contents";

export interface Deletion {
  item: ContentItem;
  plan: RemovePlan;
  chosen: ReadonlySet<string>;
}

export type ChosenFile = Pick<
  ContentUpdate,
  "source" | "fileId" | "fileName"
> & { manual?: boolean };

export interface ContentActions {
  switched: ReadonlyMap<string, boolean>;
  updating: ReadonlySet<string>;
  removing: ReadonlySet<string>;
  failure: string | null;
  deletion: Deletion | null;
  manual: ContentPlan | null;
  track: <T>(operation: Promise<T>) => Promise<T>;
  reportFailure: (message: string) => void;
  switchOn: (item: ContentItem, enabled: boolean) => void;
  update: (item: ContentItem, update: ChosenFile) => void;
  askDelete: (item: ContentItem) => void;
  toggleChosen: (path: string) => void;
  cancelDelete: () => void;
  confirmDelete: () => void;
  closeManual: () => void;
  dismissFailure: () => void;
}

interface Flip {
  enabled: boolean;
  turn: number;
  settled: ContentItem[] | null;
}

type Flips = ReadonlyMap<string, Flip>;
type Pending = ReadonlyMap<string, ContentItem[] | null>;

const UNKNOWN_FAILURE = "The change could not be made.";
const NO_FLIPS: Flips = new Map();
const NONE_PENDING: Pending = new Map();

function isPending(settled: ContentItem[] | null, items: ContentItem[]) {
  return settled === null || settled === items;
}

function started(now: Pending, keys: string[], items: ContentItem[]): Pending {
  const next = new Map<string, ContentItem[] | null>();
  for (const [key, settled] of now) {
    if (isPending(settled, items)) next.set(key, settled);
  }
  for (const key of keys) next.set(key, null);
  return next;
}

function settledAt(
  now: Pending,
  keys: string[],
  items: ContentItem[],
): Pending {
  const next = new Map(now);
  for (const key of keys) {
    if (next.has(key)) next.set(key, items);
  }
  return next;
}

function dropped(now: Pending, keys: string[]): Pending {
  const next = new Map(now);
  for (const key of keys) next.delete(key);
  return next;
}

function shownOf(
  pending: Pending,
  items: ContentItem[],
  reloaded: boolean,
): ReadonlySet<string> {
  const shown = new Set<string>();
  for (const [key, settled] of pending) {
    if (settled === null || (settled === items && reloaded)) shown.add(key);
  }
  return shown;
}

export function useContentActions(
  instance: string,
  contents: Contents,
  onDownloadStart: () => void,
): ContentActions {
  const [flips, setFlips] = useState(NO_FLIPS);
  const [updates, setUpdates] = useState(NONE_PENDING);
  const [removals, setRemovals] = useState(NONE_PENDING);
  const [failure, setFailure] = useState<string | null>(null);
  const [deletion, setDeletion] = useState<Deletion | null>(null);
  const [manual, setManual] = useState<ContentPlan | null>(null);
  const [shown, setShown] = useState(instance);
  const latest = useRef({ instance, contents, onDownloadStart });
  const plans = useRef(0);
  const turns = useRef(0);

  if (instance !== shown) {
    setShown(instance);
    setFlips(NO_FLIPS);
    setUpdates(NONE_PENDING);
    setRemovals(NONE_PENDING);
    setFailure(null);
    setDeletion(null);
    setManual(null);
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
      const { items, twins } = latest.current.contents;
      const key = contentKey(item.path, twins);
      const turn = ++turns.current;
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
      const { items, twins } = latest.current.contents;
      const keys = [contentKey(item.path, twins)];
      setFailure(null);
      setUpdates((now) => started(now, keys, items));
      const drop = () => setUpdates((now) => dropped(now, keys));
      const download = () => {
        latest.current.onDownloadStart();
        track(
          updateContent(
            of,
            update.source,
            update.fileId,
            updateDownloadOf(item, update.fileName),
          ),
        )
          .then(() => {
            if (latest.current.instance !== of) return;
            const settled = latest.current.contents.items;
            setUpdates((now) => settledAt(now, keys, settled));
          })
          .catch((error: unknown) => {
            if (latest.current.instance !== of) return;
            if (isFailure(error) && error.kind === "content-manual") {
              explain(error);
              return;
            }
            drop();
            if (isFailure(error) && error.kind === "cancelled") return;
            fail(error);
          });
      };
      const explain = (refusal: unknown) => {
        planContentFile(of, update.source, update.fileId)
          .then((plan) => {
            if (latest.current.instance !== of) return;
            if (!plan.file.download.url) {
              drop();
              setManual(plan);
            } else if (refusal === null) {
              download();
            } else {
              drop();
              fail(refusal);
            }
          })
          .catch((error: unknown) => {
            if (latest.current.instance !== of) return;
            drop();
            fail(refusal ?? error);
          });
      };
      if (update.manual) explain(null);
      else download();
    },
    [instance, track, fail],
  );

  const closeManual = useCallback(() => {
    setManual(null);
    latest.current.contents.reload();
  }, []);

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
          setDeletion({ item, plan, chosen: new Set() });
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
    const { items, twins } = latest.current.contents;
    const paths = [deletion.item.path, ...deletion.chosen];
    const keys = paths.map((path) => contentKey(path, twins));
    setDeletion(null);
    setFailure(null);
    setRemovals((now) => started(now, keys, items));
    track(removeContent(instance, paths))
      .then(() => {
        if (latest.current.instance !== of) return;
        const settled = latest.current.contents.items;
        setRemovals((now) => settledAt(now, keys, settled));
      })
      .catch((error: unknown) => {
        if (latest.current.instance !== of) return;
        setRemovals((now) => dropped(now, keys));
        fail(error);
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

  const updating = useMemo(
    () => shownOf(updates, items, reloaded),
    [updates, items, reloaded],
  );

  const removing = useMemo(
    () => shownOf(removals, items, reloaded),
    [removals, items, reloaded],
  );

  return {
    switched,
    updating,
    removing,
    failure,
    deletion,
    manual,
    track,
    reportFailure,
    switchOn,
    update,
    askDelete,
    toggleChosen,
    cancelDelete,
    confirmDelete,
    closeManual,
    dismissFailure,
  };
}
