import { follow } from "./events";
import type { ShellFailure } from "./generated/ShellFailure";
import type { UpdateDownload } from "./generated/UpdateDownload";
import type { UpdateOffer } from "./generated/UpdateOffer";
import { invoke } from "./invoke";
import { megabytes } from "./mainAction";

export type { ShellFailure, UpdateDownload, UpdateOffer };

export function checkForUpdate(): Promise<UpdateOffer | null> {
  return invoke<UpdateOffer | null>("update_check");
}

export function updatesAtStart(): Promise<boolean> {
  return invoke<boolean>("update_at_start");
}

export function installUpdate(): Promise<void> {
  return invoke<void>("update_install");
}

export function getUpdateProgress(): Promise<UpdateDownload | null> {
  return invoke<UpdateDownload | null>("update_progress");
}

export function onUpdateProgress(
  listener: (progress: UpdateDownload | null) => void,
): () => void {
  return follow<UpdateDownload | null>(
    "update-progress",
    getUpdateProgress,
    listener,
  );
}

export function updateProgressLine(progress: UpdateDownload | null): string {
  if (!progress) return "Starting the download";
  if (progress.total === null) return `${megabytes(progress.downloaded)} MB`;
  if (progress.downloaded >= progress.total) return "Installing the update";
  return `${megabytes(progress.downloaded)} of ${megabytes(progress.total)} MB`;
}

export function updatePercent(progress: UpdateDownload | null): number {
  if (!progress?.total) return 0;
  return Math.min(100, (progress.downloaded / progress.total) * 100);
}
