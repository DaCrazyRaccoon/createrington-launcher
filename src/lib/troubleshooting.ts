import type { CacheUsage } from "./generated/CacheUsage";
import { invoke } from "./invoke";

export type { CacheUsage };

export const WEBVIEW_LATER = "is cleared at the next launcher start";
export const CACHE_HINT =
  "Project data, web cache, leftover downloads and thumbnails";

export function cacheHint(usage: CacheUsage | null): string {
  return usage?.webviewClearing
    ? `${CACHE_HINT}. The web cache ${WEBVIEW_LATER}.`
    : CACHE_HINT;
}

export function openDataFolder(): Promise<void> {
  return invoke<void>("data_open");
}

export function getCacheUsage(): Promise<CacheUsage> {
  return invoke<CacheUsage>("cache_usage");
}

export function clearCache(): Promise<CacheUsage> {
  return invoke<CacheUsage>("cache_clear");
}

export function removeJava(): Promise<void> {
  return invoke<void>("java_remove");
}

export function getDiagnostics(): Promise<string> {
  return invoke<string>("diagnostics");
}

export function saveDiagnostics(): Promise<string | null> {
  return invoke<string | null>("diagnostics_save");
}

export function shareLauncherLog(): Promise<string> {
  return invoke<string>("launcher_log_share");
}
