import { useCallback, useEffect, useRef, useState } from "react";
import {
  getRemovePlan,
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
  working: boolean;
  switched: ReadonlyMap<string, boolean>;
  updating: string | null;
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

interface Updating {
  path: string;
  settled: ContentItem[] | null;
}

interface Switched {
  items: ContentItem[];
  byPath: Map<string, boolean>;
}

const UNKNOWN_FAILURE = "The change could not be made.";
const NONE: ReadonlyMap<string, boolean> = new Map();

function shownUpdate(
  updating: Updating | null,
  contents: Contents,
): string | null {
  if (!updating) return null;
  if (updating.settled === null) return updating.path;
  const awaitingReload =
    updating.settled === contents.items && !contents.failed && !contents.stale;
  return awaitingReload ? updating.path : null;
}

export function useContentActions(
  instance: string,
  contents: Contents,
  onDownloadStart: () => void,
): ContentActions {
  const [inFlight, setInFlight] = useState(0);
  const [awaiting, setAwaiting] = useState<ContentItem[] | null>(null);
  const [switched, setSwitched] = useState<Switched | null>(null);
  const [updating, setUpdating] = useState<Updating | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const [deletion, setDeletion] = useState<Deletion | null>(null);
  const [shown, setShown] = useState(instance);
  const latest = useRef({ instance, contents, onDownloadStart });
  const plans = useRef(0);

  if (instance !== shown) {
    setShown(instance);
    setInFlight(0);
    setAwaiting(null);
    setSwitched(null);
    setUpdating(null);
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
      setInFlight((count) => count + 1);
      return operation
        .then((result) => {
          if (latest.current.instance === of) {
            setAwaiting(latest.current.contents.items);
            latest.current.contents.reload();
          }
          return result;
        })
        .finally(() => {
          if (latest.current.instance !== of) return;
          setInFlight((count) => Math.max(0, count - 1));
        });
    },
    [instance],
  );

  const run = useCallback(
    (operation: Promise<unknown>, onFailure?: () => void) => {
      const of = instance;
      setFailure(null);
      track(operation).catch((error: unknown) => {
        if (latest.current.instance !== of) return;
        onFailure?.();
        if (isFailure(error) && error.kind === "cancelled") return;
        fail(error);
      });
    },
    [instance, track, fail],
  );

  const switchOn = useCallback(
    (item: ContentItem, enabled: boolean) => {
      const items = latest.current.contents.items;
      const mark = (value: boolean | null) =>
        setSwitched((now) => {
          const byPath = new Map(now?.items === items ? now.byPath : []);
          if (value === null) byPath.delete(item.path);
          else byPath.set(item.path, value);
          return { items, byPath };
        });
      mark(enabled);
      run(switchContent(instance, item.path, enabled), () => mark(null));
    },
    [instance, run],
  );

  const update = useCallback(
    (item: ContentItem, update: ChosenFile) => {
      const of = instance;
      setUpdating({ path: item.path, settled: null });
      setFailure(null);
      latest.current.onDownloadStart();
      track(updateContent(instance, update.source, update.fileId))
        .then(() => {
          if (latest.current.instance !== of) return;
          const settled = latest.current.contents.items;
          setUpdating((now) =>
            now?.path === item.path ? { path: now.path, settled } : now,
          );
        })
        .catch((error: unknown) => {
          if (latest.current.instance !== of) return;
          setUpdating(null);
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
    setDeletion(null);
    run(removeContent(instance, [deletion.item.path, ...deletion.chosen]));
  }, [instance, deletion, run]);

  const dismissFailure = useCallback(() => setFailure(null), []);
  const reportFailure = useCallback(
    (message: string) => setFailure(message),
    [],
  );

  const reloading =
    awaiting !== null &&
    awaiting === contents.items &&
    !contents.failed &&
    !contents.stale;

  return {
    working: inFlight > 0 || reloading,
    switched: switched?.items === contents.items ? switched.byPath : NONE,
    updating: shownUpdate(updating, contents),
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
