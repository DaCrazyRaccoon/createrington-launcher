import { useEffect, useState } from "react";
import { getOverrides, type Overrides } from "@/lib/settings";

export function useOverrides(open: boolean): Overrides | null {
  const [overrides, setOverrides] = useState<Overrides | null>(null);

  useEffect(() => {
    if (!open) return;
    let live = true;
    getOverrides()
      .then((loaded) => {
        if (live) setOverrides(loaded);
      })
      .catch(() => {
        if (live) setOverrides(null);
      });
    return () => {
      live = false;
    };
  }, [open]);

  return overrides;
}
