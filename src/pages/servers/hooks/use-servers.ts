import { useCallback, useEffect, useRef, useState } from "react";
import { useLatest } from "@/hooks/use-latest";
import { useLoaded } from "@/hooks/use-loaded";
import { useStops } from "@/hooks/use-stops";
import { listInstances, type Instance } from "@/lib/instances";
import {
  checkServer,
  listServers,
  starServer,
  type ServerRow,
} from "@/lib/servers";

export interface Servers {
  rows: ServerRow[] | null;
  instances: Instance[];
  failed: boolean;
  error: unknown;
  refreshing: boolean;
  retry: () => void;
  refresh: () => void;
  star: (key: string) => void;
}

const CHECK_INTERVAL_MS = 30_000;

interface Listed {
  rows: ServerRow[];
  instances: Instance[];
}

const NO_INSTANCES: Instance[] = [];

function listBoth(): Promise<Listed> {
  return Promise.all([listServers(), listInstances()]).then(
    ([rows, instances]) => ({ rows, instances }),
  );
}

export function useServers(
  active: boolean,
  playing: boolean,
  removals: number,
): Servers {
  const [listing, setListing] = useState(false);
  const [checking, setChecking] = useState<ReadonlySet<string>>(new Set());
  const generation = useRef(0);
  const stops = useStops(playing);
  const lists = useLoaded(listBoth, {
    active,
    reloadOn: [stops, removals],
    onLoaded: (listed) => {
      generation.current += 1;
      check(listed.rows.map((row) => row.key));
    },
  });
  const { change, reload } = lists;
  const rows = lists.value?.rows ?? null;
  const latestRows = useLatest(rows);
  const latestChecking = useLatest(checking);

  const patch = useCallback(
    (key: string, edit: (row: ServerRow) => ServerRow) =>
      change((now) => ({
        ...now,
        rows: now.rows.map((row) => (row.key === key ? edit(row) : row)),
      })),
    [change],
  );

  const check = useCallback(
    (keys: string[]) => {
      const of = generation.current;
      setChecking((now) => new Set([...now, ...keys]));
      keys.forEach((key) => {
        checkServer(key)
          .then((status) => {
            if (of !== generation.current) return;
            patch(key, (row) => ({ ...row, status }));
          })
          .catch(() => {
            if (of !== generation.current) return;
            patch(key, (row) =>
              row.status.state === "unknown"
                ? { ...row, status: { ...row.status, state: "offline" } }
                : row,
            );
          })
          .finally(() =>
            setChecking((now) => {
              const next = new Set(now);
              next.delete(key);
              return next;
            }),
          );
      });
    },
    [patch],
  );

  useEffect(() => {
    if (!active) return;
    const timer = setInterval(() => {
      if (document.visibilityState !== "visible") return;
      const waiting = latestChecking.current;
      const keys = (latestRows.current ?? [])
        .map((row) => row.key)
        .filter((key) => !waiting.has(key));
      if (keys.length > 0) check(keys);
    }, CHECK_INTERVAL_MS);
    return () => clearInterval(timer);
  }, [active, check, latestRows, latestChecking]);

  const list = () => {
    setListing(true);
    void reload().then(() => setListing(false));
  };

  return {
    rows,
    instances: lists.value?.instances ?? NO_INSTANCES,
    failed: lists.failed,
    error: lists.error,
    refreshing: listing || checking.size > 0,
    retry() {
      lists.retry();
      list();
    },
    refresh() {
      if (listing || checking.size > 0) return;
      list();
    },
    star(key) {
      const was = latestRows.current?.find((row) => row.key === key)?.starred;
      if (was === undefined) return;
      patch(key, (row) => ({ ...row, starred: !was }));
      starServer(key, !was).catch(() =>
        patch(key, (row) => ({ ...row, starred: was })),
      );
    },
  };
}
