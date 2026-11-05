import type { InstanceUsage } from "./generated/InstanceUsage";
import type { LogsUsage } from "./generated/LogsUsage";
import type { StorageUsage } from "./generated/StorageUsage";
import type { Tidied } from "./generated/Tidied";
import { invoke } from "./invoke";
import { sizeLabel } from "./saves";

export type { InstanceUsage, LogsUsage, StorageUsage, Tidied };

const PART_KINDS: Record<string, string> = {
  minecraft: "Minecraft",
  java: "Java",
  neoforge: "NeoForge",
  forge: "Forge",
  fabric: "Fabric",
  quilt: "Quilt",
};

export function partLabel(part: string): string {
  const slash = part.indexOf("/");
  if (slash < 0) return part;
  const kind = PART_KINDS[part.slice(0, slash)];
  return kind ? `${kind} ${part.slice(slash + 1)}` : part;
}

export function freeable(bytes: number): string {
  return bytes > 0 ? sizeLabel(bytes) : "Nothing";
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
