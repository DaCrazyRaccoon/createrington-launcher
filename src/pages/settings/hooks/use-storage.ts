import { useCallback, useEffect, useState } from "react";
import { listInstances, type Instance } from "@/lib/instances";
import {
  getLogsUsage,
  getStorageUsage,
  type LogsUsage,
  type StorageUsage,
} from "@/lib/storage";

export interface Storage {
  instances: Instance[] | null;
  usage: StorageUsage | null;
  logs: LogsUsage | null;
  failed: boolean;
  refresh: () => void;
  unusedGone: () => void;
  oldLogsGone: () => void;
}

interface Measured {
  instances: Instance[] | null;
  usage: StorageUsage | null;
  logs: LogsUsage | null;
  failed: boolean;
}

const NOTHING: Measured = {
  instances: null,
  usage: null,
  logs: null,
  failed: false,
};

let last: Measured = NOTHING;

export function useStorage(open: boolean): Storage {
  const [measured, setMeasured] = useState<Measured>(last);
  const [asked, setAsked] = useState(0);

  useEffect(() => {
    if (!open) return;
    let live = true;
    const keep = (part: Partial<Measured>) => {
      if (!live) return;
      last = { ...last, ...part };
      setMeasured(last);
    };
    keep({ failed: false });
    listInstances()
      .then((instances) => keep({ instances }))
      .catch(() => keep({ failed: true }));
    getStorageUsage()
      .then((usage) => keep({ usage }))
      .catch(() => keep({ usage: null, failed: true }));
    getLogsUsage()
      .then((logs) => keep({ logs }))
      .catch(() => keep({ logs: null, failed: true }));
    return () => {
      live = false;
    };
  }, [open, asked]);

  const refresh = useCallback(() => setAsked((count) => count + 1), []);

  const unusedGone = useCallback(() => {
    if (last.usage) {
      last = {
        ...last,
        usage: { ...last.usage, unused: { parts: [], freed: 0 } },
      };
      setMeasured(last);
    }
    refresh();
  }, [refresh]);

  const oldLogsGone = useCallback(() => {
    if (last.logs) {
      last = { ...last, logs: { ...last.logs, old: 0 } };
      setMeasured(last);
    }
    refresh();
  }, [refresh]);

  return { ...measured, refresh, unusedGone, oldLogsGone };
}
