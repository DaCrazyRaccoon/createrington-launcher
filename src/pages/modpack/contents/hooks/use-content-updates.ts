import { useCallback, useEffect, useMemo, useState } from "react";
import {
  contentKey,
  getContentUpdates,
  pathKey,
  type ContentUpdateRow,
} from "@/lib/contents";
import type { Contents } from "@/pages/modpack/contents/hooks/use-contents";

export type ContentUpdatesByPath = ReadonlyMap<string, ContentUpdateRow>;

export interface ContentUpdates {
  byPath: ContentUpdatesByPath;
  failed: boolean;
  error: unknown;
  retry: () => void;
}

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
}: ContentUpdatesInput): ContentUpdates {
  const [answered, setAnswered] = useState(NONE);
  const [refused, setRefused] = useState<{ error: unknown } | null>(null);
  const [attempt, setAttempt] = useState(0);
  const [listed, setListed] = useState(instance);

  if (instance !== listed) {
    setListed(instance);
    setAnswered(NONE);
    setRefused(null);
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
        setRefused(null);
        if (!answer.stale) return;
        return getContentUpdates(instance, true).then((refreshed) => {
          if (stale) return;
          setAnswered(refreshed.updates);
        });
      })
      .catch((error: unknown) => {
        if (!stale) setRefused({ error });
      });
    return () => {
      stale = true;
    };
  }, [instance, ready, paths, attempt]);

  const byPath = useMemo(
    () =>
      new Map(
        answered.map((update) => [contentKey(update.path, twins), update]),
      ),
    [answered, twins],
  );

  const retry = useCallback(() => {
    setRefused(null);
    setAttempt((count) => count + 1);
  }, []);

  return {
    byPath: managed ? byPath : NONE_BY_PATH,
    failed: ready && refused !== null,
    error: ready ? (refused?.error ?? null) : null,
    retry,
  };
}
