import type { InstallStatus } from "./install";
import { isInTurn, wasDropped } from "./instances";
import { invoke } from "./invoke";
import { statusProgress, type InstallProgress } from "./mainAction";

export type DownloadKind =
  "modpack" | "mod" | "resourcepack" | "shader" | "other";

export type DownloadAction = "install" | "update" | "repair";

export type DownloadStatus =
  "completed" | "cancelled" | "failed" | "interrupted";

export interface DownloadItem {
  kind: DownloadKind;
  action: DownloadAction;
  name: string;
  file: string;
  iconUrl: string | null;
}

export interface DownloadEntry extends DownloadItem {
  id: number;
  status: DownloadStatus;
  failure: string | null;
  finishedAt: number;
}

export interface RunningDownload extends DownloadItem, InstallStatus {
  instance: string;
  more: number;
}

export interface RunningDownloads {
  runs: RunningDownload[];
  revision: number;
}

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

const FAILURE_REASONS: Record<string, string> = {
  network: "No connection",
  service: "Server error",
  mismatch: "File did not match",
  download: "Download failed",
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
  "release-unavailable": "Release unavailable",
  "manual-files": "Needs manual files",
  "no-runtime": "No Java for this system",
  "content-conflict": "File already exists",
  "content-site": "Site unreachable",
};

const INTERRUPTED_REASON = "Launcher was closed";
const PREPARING: InstallProgress = { label: "Preparing...", done: 0, total: 0 };
const QUEUED: InstallProgress = { label: "Queued", done: 0, total: 0 };
const MS_PER_DAY = 86_400_000;
const TIME: Intl.DateTimeFormatOptions = { hour: "2-digit", minute: "2-digit" };
const DAY: Intl.DateTimeFormatOptions = { day: "numeric", month: "short" };
const DAY_AND_YEAR: Intl.DateTimeFormatOptions = { ...DAY, year: "numeric" };

export function getRunningDownloads(): Promise<RunningDownloads> {
  return invoke<RunningDownloads>("downloads_running");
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

export function dayOf(date: Date): number {
  return new Date(
    date.getFullYear(),
    date.getMonth(),
    date.getDate(),
  ).getTime();
}

export function finishedLabel(finishedAt: number, now: Date): string {
  const at = new Date(finishedAt * 1000);
  const time = at.toLocaleTimeString(undefined, TIME);
  const days = Math.round((dayOf(now) - dayOf(at)) / MS_PER_DAY);
  if (days === 0) return `Today, ${time}`;
  if (days === 1) return `Yesterday, ${time}`;
  if (at.getFullYear() !== now.getFullYear()) {
    return at.toLocaleDateString(undefined, DAY_AND_YEAR);
  }
  return `${at.toLocaleDateString(undefined, DAY)}, ${time}`;
}

let pending: PendingDownload[] = [];
let announcements = 0;
const pendingListeners = new Set<() => void>();

function setPending(next: PendingDownload[]) {
  pending = next;
  pendingListeners.forEach((listener) => listener());
}

export function getPendingDownloads(): PendingDownload[] {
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
