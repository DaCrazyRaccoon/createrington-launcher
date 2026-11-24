import { useSyncExternalStore } from "react";
import { lookNow, onThemeChange, type Look } from "@/lib/theme";

export function useThemeLook(): Look {
  return useSyncExternalStore(onThemeChange, lookNow);
}
