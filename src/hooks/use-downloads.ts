import {
  useCallback,
  useEffect,
  useMemo,
  useState,
  useSyncExternalStore,
} from "react";
import {
  activeDownloads,
  forgetDownloads,
  getDownloadHistory,
  getPendingDownloads,
  getRunningDownloads,
  onPendingDownloads,
  reportedInstance,
  type ActiveDownload,
  type DownloadEntry,
  type RunningDownload,
  type ShownRun,
} from "@/lib/downloads";
import { cancelInstall } from "@/lib/install";
import type { MainAction } from "@/hooks/use-main-action";

export interface Downloads {
  active: ActiveDownload[];
  history: DownloadEntry[];
  loading: boolean;
  failed: boolean;
  retry: () => void;
  forget: (ids: number[]) => void;
  cancel: (instance: string) => void;
}

const BUSY_INTERVAL_MS = 250;
const IDLE_INTERVAL_MS = 1000;
const NO_RUNS: RunningDownload[] = [];
const NO_HISTORY: DownloadEntry[] = [];

export function useDownloads(
  instance: string,
  modpack: string,
  action: MainAction,
): Downloads {
  const [runs, setRuns] = useState(NO_RUNS);
  const [revision, setRevision] = useState<number | null>(null);
  const [history, setHistory] = useState<DownloadEntry[] | null>(null);
  const [failed, setFailed] = useState(false);
  const [attempt, setAttempt] = useState(0);
  const pending = useSyncExternalStore(onPendingDownloads, getPendingDownloads);
  const busy = action.busy || pending.length > 0;

  useEffect(() => {
    let stopped = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const poll = () => {
      getRunningDownloads()
        .then((now) => {
          if (stopped) return;
          setRuns((before) =>
            before.length === 0 && now.runs.length === 0 ? before : now.runs,
          );
          setRevision(now.revision);
          const on = busy || now.runs.length > 0;
          timer = setTimeout(poll, on ? BUSY_INTERVAL_MS : IDLE_INTERVAL_MS);
        })
        .catch(() => {
          if (!stopped) timer = setTimeout(poll, IDLE_INTERVAL_MS);
        });
    };
    poll();
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  }, [busy]);

  useEffect(() => {
    if (revision === null) return;
    let stale = false;
    getDownloadHistory()
      .then((entries) => {
        if (stale) return;
        setHistory(entries);
        setFailed(false);
      })
      .catch(() => {
        if (!stale) setFailed(true);
      });
    return () => {
      stale = true;
    };
  }, [revision, attempt]);

  const retry = useCallback(() => setAttempt((count) => count + 1), []);

  const forget = useCallback((ids: number[]) => {
    const gone = new Set(ids);
    setHistory((now) => now && now.filter((entry) => !gone.has(entry.id)));
    forgetDownloads(ids).catch(() => setAttempt((count) => count + 1));
  }, []);

  const cancel = useCallback((of: string) => {
    cancelInstall(of).catch(() => undefined);
  }, []);

  const { working, label, progress, cancellable } = action;
  const [reportedBefore, setReported] = useState<string | null>(null);
  const reported = reportedInstance(reportedBefore, instance, working, runs);
  if (reported !== reportedBefore) setReported(reported);

  const unreported = working && action.contentLocked && reported !== instance;
  const active = useMemo(() => {
    const shown: ShownRun | null =
      unreported && progress
        ? { instance, name: modpack, label, progress, cancellable }
        : null;
    return activeDownloads(runs, pending, shown);
  }, [
    runs,
    pending,
    instance,
    modpack,
    unreported,
    label,
    progress,
    cancellable,
  ]);

  return {
    active,
    history: history ?? NO_HISTORY,
    loading: history === null && !failed,
    failed,
    retry,
    forget,
    cancel,
  };
}
