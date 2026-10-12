import { useCallback, useEffect, useRef, useState } from "react";
import { listInstances, type Instance } from "../lib/instances";
import {
  addServer,
  checkServer,
  listServers,
  removeServer,
  starServer,
  type ServerRow,
  type ServerStatus,
} from "../lib/servers";

export interface Servers {
  rows: ServerRow[] | null;
  instances: Instance[];
  failed: boolean;
  checking: ReadonlySet<string>;
  retry: () => void;
  star: (key: string) => void;
  add: (instance: string, name: string, address: string) => Promise<void>;
  remove: (key: string) => void;
}

const CHECK_INTERVAL_MS = 30_000;

export function useServers(
  active: boolean,
  playing: boolean,
  removals: number,
): Servers {
  const [rows, setRows] = useState<ServerRow[] | null>(null);
  const [instances, setInstances] = useState<Instance[]>([]);
  const [failed, setFailed] = useState(false);
  const [checking, setChecking] = useState<ReadonlySet<string>>(new Set());
  const [round, setRound] = useState(0);
  const generation = useRef(0);
  const latestRows = useRef(rows);

  useEffect(() => {
    latestRows.current = rows;
  });

  const [wasPlaying, setWasPlaying] = useState(playing);
  const [seenRemovals, setSeenRemovals] = useState(removals);
  if (playing !== wasPlaying) {
    setWasPlaying(playing);
    if (!playing) setRound(round + 1);
  }
  if (removals !== seenRemovals) {
    setSeenRemovals(removals);
    setRound(round + 1);
  }

  const applyStatus = useCallback(
    (key: string, status: ServerStatus, of: number) => {
      if (of !== generation.current) return;
      setRows(
        (now) =>
          now?.map((row) => (row.key === key ? { ...row, status } : row)) ??
          now,
      );
    },
    [],
  );

  const check = useCallback(
    (keys: string[]) => {
      const of = generation.current;
      setChecking((now) => new Set([...now, ...keys]));
      keys.forEach((key) => {
        checkServer(key)
          .then((status) => applyStatus(key, status, of))
          .catch(() => undefined)
          .finally(() =>
            setChecking((now) => {
              const next = new Set(now);
              next.delete(key);
              return next;
            }),
          );
      });
    },
    [applyStatus],
  );

  useEffect(() => {
    if (!active) return;
    const of = ++generation.current;
    Promise.all([listServers(), listInstances()])
      .then(([listed, known]) => {
        if (of !== generation.current) return;
        setRows(listed);
        setInstances(known);
        setFailed(false);
        check(listed.map((row) => row.key));
      })
      .catch(() => {
        if (of !== generation.current) return;
        setFailed(true);
      });
  }, [active, round, check]);

  useEffect(() => {
    if (!active) return;
    const timer = setInterval(() => {
      if (document.visibilityState !== "visible") return;
      const keys = latestRows.current?.map((row) => row.key) ?? [];
      if (keys.length > 0) check(keys);
    }, CHECK_INTERVAL_MS);
    return () => clearInterval(timer);
  }, [active, check]);

  return {
    rows,
    instances,
    failed,
    checking,
    retry() {
      setFailed(false);
      setRound((now) => now + 1);
    },
    star(key) {
      const was = latestRows.current?.find((row) => row.key === key)?.starred;
      if (was === undefined) return;
      const flip = (to: boolean) =>
        setRows(
          (now) =>
            now?.map((row) =>
              row.key === key ? { ...row, starred: to } : row,
            ) ?? now,
        );
      flip(!was);
      starServer(key, !was).catch(() => flip(was));
    },
    add(instance, name, address) {
      return addServer(instance, name, address).then((added) => {
        setRows((now) => [...(now ?? []), added]);
        check([added.key]);
      });
    },
    remove(key) {
      setRows((now) => now?.filter((row) => row.key !== key) ?? now);
      removeServer(key).catch(() => setRound((now) => now + 1));
    },
  };
}
