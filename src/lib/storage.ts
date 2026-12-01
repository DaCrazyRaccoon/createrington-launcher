import { t } from "@lingui/core/macro";
import { sizeLabel } from "./format";
import type { LogsUsage } from "./generated/LogsUsage";
import type { StorageUsage } from "./generated/StorageUsage";
import type { Tidied } from "./generated/Tidied";
import { invoke } from "./invoke";
import { LOADER_NAMES } from "./loaders";

export type { LogsUsage, StorageUsage, Tidied };

const PART_KINDS: Record<string, string> = {
  minecraft: "Minecraft",
  java: "Java",
  ...LOADER_NAMES,
};

export function partLabel(part: string): string {
  const slash = part.indexOf("/");
  if (slash < 0) return part;
  const kind = PART_KINDS[part.slice(0, slash)];
  return kind ? `${kind} ${part.slice(slash + 1)}` : part;
}

export function freeable(bytes: number): string {
  return bytes > 0 ? sizeLabel(bytes) : t`Nothing`;
}

export function getStorageUsage(): Promise<StorageUsage> {
  return invoke<StorageUsage>("storage_usage");
}

export function getLogsUsage(): Promise<LogsUsage> {
  return invoke<LogsUsage>("logs_usage");
}

export function removeUnused(): Promise<Tidied> {
  return invoke<Tidied>("unused_remove");
}

export function removeOldLogs(): Promise<number> {
  return invoke<number>("logs_remove_old");
}
