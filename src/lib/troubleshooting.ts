import { i18n } from "@lingui/core";
import { msg, t } from "@lingui/core/macro";
import type { CacheUsage } from "./generated/CacheUsage";
import { invoke } from "./invoke";

export type { CacheUsage };

export const CACHE_HINT = msg`Project data, web cache, leftover downloads and thumbnails`;

export function cacheHint(usage: CacheUsage | null): string {
  return usage?.webviewClearing
    ? t`Project data, web cache, leftover downloads and thumbnails. The web cache is cleared at the next launcher start.`
    : i18n._(CACHE_HINT);
}

export function webCacheInUseText(): string {
  return t`The web cache is in use, so it is cleared at the next launcher start.`;
}

export function webCacheLaterText(): string {
  return t`The web cache is cleared at the next launcher start`;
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
