import { useSyncExternalStore } from "react";
import { darkNow, onThemeChange } from "@/lib/theme";

export function useDarkTheme(): boolean {
  return useSyncExternalStore(onThemeChange, darkNow);
}
