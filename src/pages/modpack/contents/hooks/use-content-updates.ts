import { useEffect, useMemo, useState } from "react";
import {
  contentKey,
  getContentUpdates,
  pathKey,
  type ContentUpdateRow,
} from "@/lib/contents";
import type { Contents } from "@/pages/modpack/contents/hooks/use-contents";

export type ContentUpdatesByPath = ReadonlyMap<string, ContentUpdateRow>;

const NONE: ContentUpdateRow[] = [];
const NONE_BY_PATH: ContentUpdatesByPath = new Map();

interface ContentUpdatesInput {
  instance: string;
  managed: boolean;
  wanted: boolean;
  contents: Contents;
  eager: boolean;
}

export function useContentUpdates({
  instance,
  managed,
  wanted,
  contents,
  eager,
}: ContentUpdatesInput): ContentUpdatesByPath {
  const [answered, setAnswered] = useState(NONE);
  const [listed, setListed] = useState(instance);

  if (instance !== listed) {
    setListed(instance);
    setAnswered(NONE);
  }

  const { items, twins } = contents;
  const ready =
    managed && wanted && (eager || (!contents.loading && !contents.failed));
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
        setAnswered(answer.updates);
        if (!answer.stale) return;
        return getContentUpdates(instance, true).then((refreshed) => {
          if (stale) return;
          setAnswered(refreshed.updates);
        });
      })
      .catch(() => undefined);
    return () => {
      stale = true;
    };
  }, [instance, ready, paths]);

  const byPath = useMemo(
    () =>
      new Map(
        answered.map((update) => [contentKey(update.path, twins), update]),
      ),
    [answered, twins],
  );

  return managed ? byPath : NONE_BY_PATH;
}
