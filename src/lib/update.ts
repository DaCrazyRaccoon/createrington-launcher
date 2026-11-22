import { follow } from "./events";
import type { ShellFailure } from "./generated/ShellFailure";
import type { UpdateDownload } from "./generated/UpdateDownload";
import type { UpdateOffer } from "./generated/UpdateOffer";
import { invoke } from "./invoke";
import { megabytes } from "./mainAction";

export type { ShellFailure, UpdateDownload, UpdateOffer };

export type UpdateState =
  | { status: "offered" }
  | { status: "installing"; progress: UpdateDownload | null }
  | { status: "failed"; error: string };

export interface AvailableUpdate {
  version: string;
  downloadUrl: string;
  manual: boolean;
  state: UpdateState;
}

export interface UpdateStanding {
  available: AvailableUpdate | null;
  required: boolean;
  holding: boolean;
}

export type UpdateScreen =
  | { kind: "required" }
  | { kind: "updating"; version: string; progress: UpdateDownload | null }
  | { kind: "start" };

export function isInstalling(update: AvailableUpdate | null): boolean {
  return update?.state.status === "installing";
}

export function progressOf(
  update: AvailableUpdate | null,
): UpdateDownload | null {
  return update?.state.status === "installing" ? update.state.progress : null;
}

export function failureOf(update: AvailableUpdate | null): string | null {
  return update?.state.status === "failed" ? update.state.error : null;
}

export function offerOf(update: UpdateStanding): AvailableUpdate | null {
  return update.required || update.holding ? null : update.available;
}

export function screenOf(update: UpdateStanding): UpdateScreen | null {
  if (update.required) return { kind: "required" };
  if (!update.holding) return null;
  const { available } = update;
  return available?.state.status === "installing"
    ? {
        kind: "updating",
        version: available.version,
        progress: available.state.progress,
      }
    : { kind: "start" };
}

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
