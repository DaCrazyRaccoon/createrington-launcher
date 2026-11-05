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
  refresh: () => void;
}

interface Measured {
  instances: Instance[] | null;
  usage: StorageUsage | null;
  logs: LogsUsage | null;
}

const NOTHING: Measured = { instances: null, usage: null, logs: null };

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
    listInstances()
      .then((instances) => keep({ instances }))
      .catch(() => undefined);
    getStorageUsage()
      .then((usage) => keep({ usage }))
      .catch(() => undefined);
    getLogsUsage()
      .then((logs) => keep({ logs }))
      .catch(() => undefined);
    return () => {
      live = false;
    };
  }, [open, asked]);

  const refresh = useCallback(() => setAsked((count) => count + 1), []);

  return { ...measured, refresh };
}
