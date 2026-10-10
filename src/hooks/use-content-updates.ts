import { useEffect, useMemo, useState } from "react";
import {
  getContentUpdates,
  pathKey,
  type ContentUpdate,
} from "../lib/contents";
import type { Contents } from "./use-contents";

export type ContentUpdatesByPath = ReadonlyMap<string, ContentUpdate>;

const NONE: ContentUpdatesByPath = new Map();

function byPathOf(updates: ContentUpdate[]): Map<string, ContentUpdate> {
  return new Map(updates.map((update) => [pathKey(update.path), update]));
}

export function useContentUpdates(
  instance: string,
  active: boolean,
  contents: Contents,
): ContentUpdatesByPath {
  const [answered, setAnswered] = useState<ContentUpdatesByPath>(NONE);
  const [listed, setListed] = useState(instance);

  if (instance !== listed) {
    setListed(instance);
    setAnswered(NONE);
  }

  const items = contents.items;
  const ready = active && !contents.loading && !contents.failed;
  const paths = useMemo(
    () => items.map((item) => pathKey(item.path)).join("\n"),
    [items],
  );

  useEffect(() => {
    if (!ready) return;
    let stale = false;
    getContentUpdates(instance, false)
      .then((answer) => {
        if (stale) return;
        setAnswered(byPathOf(answer.updates));
        if (!answer.stale) return;
        return getContentUpdates(instance, true).then((refreshed) => {
          if (stale) return;
          setAnswered(byPathOf(refreshed.updates));
        });
      })
      .catch(() => undefined);
    return () => {
      stale = true;
    };
  }, [instance, ready, paths]);

  return active ? answered : NONE;
}
