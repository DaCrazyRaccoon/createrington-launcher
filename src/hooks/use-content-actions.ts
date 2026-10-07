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

export interface ContentActions {
  working: boolean;
  switched: ReadonlyMap<string, boolean>;
  failure: string | null;
  deletion: Deletion | null;
  switchOn: (item: ContentItem, enabled: boolean) => void;
  update: (item: ContentItem, update: ContentUpdate) => void;
  askDelete: (item: ContentItem) => void;
  toggleChosen: (path: string) => void;
  cancelDelete: () => void;
  confirmDelete: () => void;
  dismissFailure: () => void;
}

interface Switched {
  items: ContentItem[];
  byPath: Map<string, boolean>;
}

const UNKNOWN_FAILURE = "The change could not be made.";
const NONE: ReadonlyMap<string, boolean> = new Map();

export function useContentActions(
  instance: string,
  contents: Contents,
): ContentActions {
  const [working, setWorking] = useState(false);
  const [switched, setSwitched] = useState<Switched | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const [deletion, setDeletion] = useState<Deletion | null>(null);
  const [shown, setShown] = useState(instance);
  const latest = useRef(contents);

  if (instance !== shown) {
    setShown(instance);
    setSwitched(null);
    setFailure(null);
    setDeletion(null);
  }

  useEffect(() => {
    latest.current = contents;
  });

  const fail = useCallback((error: unknown) => {
    setFailure(isFailure(error) ? error.message : UNKNOWN_FAILURE);
  }, []);

  const switchOn = useCallback(
    (item: ContentItem, enabled: boolean) => {
      const items = latest.current.items;
      const mark = (value: boolean | null) =>
        setSwitched((now) => {
          const byPath = new Map(now?.items === items ? now.byPath : []);
          if (value === null) byPath.delete(item.path);
          else byPath.set(item.path, value);
          return { items, byPath };
        });
      mark(enabled);
      setFailure(null);
      switchContent(instance, item.path, enabled)
        .then(() => latest.current.reload())
        .catch((error: unknown) => {
          mark(null);
          fail(error);
        });
    },
    [instance, fail],
  );

  const update = useCallback(
    (_item: ContentItem, update: ContentUpdate) => {
      setFailure(null);
      setWorking(true);
      updateContent(instance, update.source, update.fileId)
        .then(() => latest.current.reload())
        .catch(fail)
        .finally(() => setWorking(false));
    },
    [instance, fail],
  );

  const askDelete = useCallback(
    (item: ContentItem) => {
      setFailure(null);
      getRemovePlan(instance, item.path)
        .then((plan) =>
          setDeletion({ item, plan, chosen: new Set(plan.onlyNeeded) }),
        )
        .catch(fail);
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

  const cancelDelete = useCallback(() => setDeletion(null), []);

  const confirmDelete = useCallback(() => {
    if (!deletion) return;
    setDeletion(null);
    setWorking(true);
    removeContent(instance, [deletion.item.path, ...deletion.chosen])
      .then(() => latest.current.reload())
      .catch(fail)
      .finally(() => setWorking(false));
  }, [instance, deletion, fail]);

  const dismissFailure = useCallback(() => setFailure(null), []);

  return {
    working,
    switched: switched?.items === contents.items ? switched.byPath : NONE,
    failure,
    deletion,
    switchOn,
    update,
    askDelete,
    toggleChosen,
    cancelDelete,
    confirmDelete,
    dismissFailure,
  };
}
