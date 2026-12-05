import { t } from "@lingui/core/macro";
import { follow } from "./events";
import { numberLabel } from "./format";
import type { UpdateDownload } from "./generated/UpdateDownload";
import type { UpdateOffer } from "./generated/UpdateOffer";
import { invoke } from "./invoke";
import { megabytes } from "./main-action";

export type { UpdateDownload, UpdateOffer };

export type UpdateState =
  | { status: "offered" }
  | { status: "installing"; progress: UpdateDownload | null }
  | { status: "saving"; progress: UpdateDownload | null }
  | { status: "saved"; folder: string }
  | { status: "failed"; error: string; downloadHelps: boolean };

export interface AvailableUpdate {
  version: string;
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

export function isSaving(update: AvailableUpdate | null): boolean {
  return update?.state.status === "saving";
}

export function isBusy(update: AvailableUpdate | null): boolean {
  return isInstalling(update) || isSaving(update);
}

export function progressOf(
  update: AvailableUpdate | null,
): UpdateDownload | null {
  const state = update?.state;
  return state?.status === "installing" || state?.status === "saving"
    ? state.progress
    : null;
}

export function isDownloadOffered(update: AvailableUpdate | null): boolean {
  return update?.state.status === "failed" && update.state.downloadHelps;
}

export function savedLine(update: AvailableUpdate | null): string | null {
  if (update?.state.status !== "saved") return null;
  const { folder } = update.state;
  return update.manual
    ? t`Package saved to ${folder}. Install it over this launcher.`
    : t`Installer saved to ${folder}. Run it to update.`;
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

export function stopUpdate(): Promise<void> {
  return invoke<void>("update_stop");
}

export function downloadUpdate(): Promise<string> {
  return invoke<string>("update_download");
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

export function isDownloaded(progress: UpdateDownload | null): boolean {
  return progress?.whole === true;
}

export function updateProgressLine(
  progress: UpdateDownload | null,
  saving = false,
): string {
  if (!progress) return t`Starting download`;
  if (isDownloaded(progress)) {
    return saving ? t`Saving update` : t`Installing update`;
  }
  const done = numberLabel(megabytes(progress.downloaded));
  if (progress.total === null) return t`${done} MB`;
  const total = numberLabel(megabytes(progress.total));
  return t`${done} of ${total} MB`;
}

export function updatePercent(progress: UpdateDownload | null): number {
  if (isDownloaded(progress)) return 100;
  if (!progress?.total) return 0;
  return Math.min(100, (progress.downloaded / progress.total) * 100);
}
