import { useEffect, useState } from "react";
import {
  clearCache,
  getCacheUsage,
  type CacheUsage,
} from "@/lib/troubleshooting";

export interface Cache {
  usage: CacheUsage | null;
  clearing: boolean;
  clear: () => Promise<void>;
}

let last: CacheUsage | null = null;

export function useCache(open: boolean): Cache {
  const [usage, setUsage] = useState<CacheUsage | null>(last);
  const [clearing, setClearing] = useState(false);

  useEffect(() => {
    if (!open) return;
    let live = true;
    getCacheUsage()
      .then((loaded) => {
        last = loaded;
        if (live) setUsage(loaded);
      })
      .catch(() => undefined);
    return () => {
      live = false;
    };
  }, [open]);

  function clear() {
    setClearing(true);
    return clearCache()
      .then((cleared) => {
        last = cleared;
        setUsage(cleared);
      })
      .finally(() => setClearing(false));
  }

  return { usage, clearing, clear };
}
