import { useSyncExternalStore } from "react";
import { isDarkNow, onThemeChange } from "@/lib/theme";

export function useDarkTheme(): boolean {
  return useSyncExternalStore(onThemeChange, isDarkNow);
}
