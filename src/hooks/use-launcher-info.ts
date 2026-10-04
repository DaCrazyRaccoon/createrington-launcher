import { useEffect, useState } from "react";
import { getLauncherInfo, type LauncherInfo } from "../lib/launcher";

export function useLauncherInfo(): LauncherInfo | null {
  const [info, setInfo] = useState<LauncherInfo | null>(null);

  useEffect(() => {
    getLauncherInfo()
      .then(setInfo)
      .catch(() => setInfo(null));
  }, []);

  return info;
}
