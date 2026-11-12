import { follow } from "./events";
import type { ContentKind } from "./generated/ContentKind";
import type { DownloadAction } from "./generated/DownloadAction";
import type { DownloadEntry } from "./generated/DownloadEntry";
import type { DownloadItem } from "./generated/DownloadItem";
import type { DownloadKind } from "./generated/DownloadKind";
import type { DownloadStatus } from "./generated/DownloadStatus";
import type { InstallFailureKind } from "./generated/InstallFailureKind";
import type { RunningDownload } from "./generated/RunningDownload";
import type { RunningDownloads } from "./generated/RunningDownloads";
import { isInTurn, wasDropped } from "./instances";
import { invoke } from "./invoke";
import {
  labelOnly,
  percent,
  statusProgress,
  type InstallProgress,
} from "./mainAction";
import { whenLabel } from "./when";

export { dayOf } from "./when";
export type {
  DownloadAction,
  DownloadEntry,
  DownloadItem,
  DownloadKind,
  DownloadStatus,
  RunningDownload,
  RunningDownloads,
};

export interface PendingDownload extends DownloadItem {
  id: number;
  instance: string;
  queued: boolean;
}

export interface ShownRun {
  instance: string;
  name: string;
  label: string;
  progress: InstallProgress;
  cancellable: boolean;
}

export interface ActiveDownload {
  key: string;
  instance: string;
  kind: DownloadKind;
  name: string;
  iconUrl: string | null;
  detail: string;
  queued: boolean;
  progress: InstallProgress;
  cancellable: boolean;
}

export const KIND_LABELS: Record<DownloadKind, string> = {
  modpack: "Modpack",
  mod: "Mod",
  resourcepack: "Resource pack",
  shader: "Shader",
  other: "Other",
};

export const ACTION_LABELS: Record<DownloadAction, string> = {
  install: "Install",
  update: "Update",
  repair: "Repair",
};

export const STATUS_LABELS: Record<DownloadStatus, string> = {
  completed: "Completed",
  cancelled: "Cancelled",
  failed: "Failed",
  interrupted: "Interrupted",
};

const DOWNLOAD_KINDS: DownloadKind[] = [
  "modpack",
  "mod",
  "resourcepack",
  "shader",
];

export function downloadKindOf(kind: ContentKind): DownloadKind {
  return DOWNLOAD_KINDS.find((known) => known === kind) ?? "other";
}

const FAILURE_REASONS: Partial<Record<InstallFailureKind, string>> = {
  network: "No connection",
  service: "Server error",
  mismatch: "File did not match",
  download: "Download failed",
  refused: "Download refused",
  response: "Unexpected answer",
  disk: "Could not write files",
  "disk-full": "Disk full",
  processor: "Loader setup failed",
  stopped: "Stopped unexpectedly",
  "signed-out": "Signed out",
  "app-unavailable": "Createrington unreachable",
  app: "Createrington error",
  "no-pack": "No release yet",
  "pack-gone": "Modpack no longer offered",
  "pack-file-gone": "Modpack file missing",
  "release-unavailable": "Release unavailable",
  "manual-files": "Needs manual files",
  "pack-files-unresolved": "Files cannot be placed",
  "no-runtime": "No Java for this system",
  "content-conflict": "File already exists",
  "content-site": "Site unreachable",
};

const DOWNLOADS_RUNNING_EVENT = "downloads-running";
const INTERRUPTED_REASON = "Launcher was closed";
const PREPARING: InstallProgress = labelOnly("Preparing...");
const QUEUED: InstallProgress = labelOnly("Queued");

export function getRunningDownloads(): Promise<RunningDownloads> {
  return invoke<RunningDownloads>("downloads_running");
}

export function onRunningDownloads(
  listener: (now: RunningDownloads) => void,
): () => void {
  return follow<RunningDownloads>(
    DOWNLOADS_RUNNING_EVENT,
    getRunningDownloads,
    listener,
  );
}

export function getDownloadHistory(): Promise<DownloadEntry[]> {
  return invoke<DownloadEntry[]>("downloads_history");
}

export function forgetDownloads(ids: number[]): Promise<void> {
  return invoke<void>("downloads_forget", { ids });
}

export function recordDropped(item: DownloadItem): Promise<void> {
  return invoke<void>("downloads_dropped", { item });
}

export function detailOf(item: DownloadItem, more = 0): string {
  const detail = `${ACTION_LABELS[item.action]} · ${item.file}`;
  return more > 0 ? `${detail} and ${more} more` : detail;
}

export function reasonOf(entry: DownloadEntry): string | null {
  if (entry.status === "interrupted") return INTERRUPTED_REASON;
  if (entry.status !== "failed" || !entry.failure) return null;
  return FAILURE_REASONS[entry.failure] ?? null;
}

export function finishedLabel(finishedAt: number, now: Date): string {
  return whenLabel(new Date(finishedAt * 1000), now);
}

let pending: PendingDownload[] = [];
let announcements = 0;
const pendingListeners = new Set<() => void>();

function setPending(next: PendingDownload[]) {
  pending = next;
  pendingListeners.forEach((listener) => listener());
}

export function pendingDownloadsNow(): PendingDownload[] {
  return pending;
}

export function onPendingDownloads(listener: () => void): () => void {
  pendingListeners.add(listener);
  return () => {
    pendingListeners.delete(listener);
  };
}

export function announced<T>(
  instance: string,
  item: DownloadItem | undefined,
  start: (onTurn?: () => void) => Promise<T>,
): Promise<T> {
  if (!item) return start();
  const id = ++announcements;
  setPending([
    ...pending,
    { ...item, id, instance, queued: isInTurn(instance) },
  ]);
  const started = () =>
    setPending(
      pending.map((waiting) =>
        waiting.id === id ? { ...waiting, queued: false } : waiting,
      ),
    );
  const ended = () =>
    setPending(pending.filter((waiting) => waiting.id !== id));
  return start(started)
    .catch((error: unknown) => {
      if (wasDropped(error)) recordDropped(item).catch(() => undefined);
      throw error;
    })
    .finally(ended);
}

export function reportedInstance(
  before: string | null,
  instance: string,
  working: boolean,
  runs: RunningDownload[],
): string | null {
  if (!working) return null;
  if (runs.some((run) => run.instance === instance)) return instance;
  return before === instance ? instance : null;
}

export function activeDownloads(
  runs: RunningDownload[],
  waiting: PendingDownload[],
  shown: ShownRun | null,
): ActiveDownload[] {
  const covered = new Set(runs.map((run) => run.instance));
  const active: ActiveDownload[] = runs.map((run) => ({
    key: `run-${run.instance}`,
    instance: run.instance,
    kind: run.kind,
    name: run.name,
    iconUrl: run.iconUrl,
    detail: detailOf(run, run.more),
    queued: false,
    progress: statusProgress(run),
    cancellable: run.cancellable,
  }));
  const ofPending = (item: PendingDownload): ActiveDownload => ({
    key: `pending-${item.id}`,
    instance: item.instance,
    kind: item.kind,
    name: item.name,
    iconUrl: item.iconUrl,
    detail: detailOf(item),
    queued: item.queued,
    progress: item.queued ? QUEUED : PREPARING,
    cancellable: !item.queued,
  });
  for (const item of waiting) {
    if (item.queued || covered.has(item.instance)) continue;
    covered.add(item.instance);
    active.push(ofPending(item));
  }
  if (shown && !covered.has(shown.instance)) {
    active.push({
      key: `shown-${shown.instance}`,
      instance: shown.instance,
      kind: "modpack",
      name: shown.name,
      iconUrl: null,
      detail: shown.label,
      queued: false,
      progress: shown.progress,
      cancellable: shown.cancellable,
    });
  }
  for (const item of waiting) {
    if (item.queued) active.push(ofPending(item));
  }
  return active;
}

export function downloadsLabel(active: ActiveDownload[]): string {
  const running = active.filter((item) => !item.queued);
  const parts = ["Downloads"];
  if (running.length > 0) parts.push(`${running.length} running`);
  const waiting = active.length - running.length;
  if (waiting > 0) parts.push(`${waiting} waiting`);
  if (running.length > 0) parts.push(`${percent(running[0].progress)}%`);
  return parts.join(", ");
}
