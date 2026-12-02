import { i18n, type MessageDescriptor } from "@lingui/core";
import { msg, plural, t } from "@lingui/core/macro";
import { kindLabel } from "./contents/kinds";
import { follow } from "./events";
import { percentLabel, whenLabel } from "./format";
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
import { listenerSet } from "./listeners";
import {
  labelOnly,
  percent,
  statusProgress,
  type InstallProgress,
} from "./main-action";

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

export const STATUS_LABELS: Record<DownloadStatus, MessageDescriptor> = {
  completed: msg`Completed`,
  cancelled: msg`Canceled`,
  failed: msg`Failed`,
  interrupted: msg`Interrupted`,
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

export function downloadKindLabel(kind: DownloadKind): string {
  return kind === "other"
    ? t({
        message: "Other",
        comment:
          "Kind of a download that is not a modpack, mod, resource pack or shader",
      })
    : kindLabel(kind);
}

const FAILURE_REASONS: Partial<Record<InstallFailureKind, MessageDescriptor>> =
  {
    network: msg`No connection`,
    service: msg`Server error`,
    mismatch: msg`File mismatch`,
    download: msg`Download failed`,
    refused: msg`Download refused`,
    response: msg`Unexpected response`,
    disk: msg`Could not write files`,
    "disk-full": msg`Disk full`,
    processor: msg`Loader setup failed`,
    stopped: msg`Stopped unexpectedly`,
    "signed-out": msg`Signed out`,
    "app-unavailable": msg`Createrington unreachable`,
    app: msg`Createrington error`,
    "no-pack": msg`No release yet`,
    "pack-gone": msg`Modpack no longer offered`,
    "pack-file-gone": msg`Modpack file missing`,
    "release-unavailable": msg`Release unavailable`,
    "manual-files": msg`Needs manual download`,
    "pack-files-unresolved": msg`Could not place files`,
    "in-the-way": msg`Files in the way`,
    "no-runtime": msg`No Java for this system`,
    "content-conflict": msg`File already exists`,
    "content-site": msg`Site unreachable`,
  };

export function getRunningDownloads(): Promise<RunningDownloads> {
  return invoke<RunningDownloads>("downloads_running");
}

export function onRunningDownloads(
  listener: (now: RunningDownloads) => void,
): () => void {
  return follow<RunningDownloads>(
    "downloads-running",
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

function detailOfOne(action: DownloadAction, file: string): string {
  switch (action) {
    case "install":
      return t`Install · ${file}`;
    case "update":
      return t`Update · ${file}`;
    case "repair":
      return t`Repair · ${file}`;
  }
}

function detailOfSeveral(
  action: DownloadAction,
  file: string,
  more: number,
): string {
  switch (action) {
    case "install":
      return plural(more, {
        one: `Install · ${file} and # more`,
        other: `Install · ${file} and # more`,
      });
    case "update":
      return plural(more, {
        one: `Update · ${file} and # more`,
        other: `Update · ${file} and # more`,
      });
    case "repair":
      return plural(more, {
        one: `Repair · ${file} and # more`,
        other: `Repair · ${file} and # more`,
      });
  }
}

export function detailOf(item: DownloadItem, more = 0): string {
  return more > 0
    ? detailOfSeveral(item.action, item.file, more)
    : detailOfOne(item.action, item.file);
}

export function reasonOf(entry: DownloadEntry): string | null {
  if (entry.status === "interrupted") return t`Launcher closed`;
  if (entry.status !== "failed" || !entry.failure) return null;
  const reason = FAILURE_REASONS[entry.failure];
  return reason ? i18n._(reason) : null;
}

export function finishedLabel(finishedAt: number, now: Date): string {
  return whenLabel(new Date(finishedAt * 1000), now);
}

let pending: PendingDownload[] = [];
let announcements = 0;
const pendingListeners = listenerSet();

function setPending(next: PendingDownload[]) {
  pending = next;
  pendingListeners.tell();
}

export function pendingDownloadsNow(): PendingDownload[] {
  return pending;
}

export function onPendingDownloads(listener: () => void): () => void {
  return pendingListeners.add(listener);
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
    progress: labelOnly(item.queued ? t`Queued` : t`Preparing`),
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
  const runs = active.filter((item) => !item.queued);
  const running = runs.length;
  const waiting = active.length - running;
  if (running === 0) {
    return waiting > 0
      ? plural(waiting, {
          one: "Downloads, # waiting",
          other: "Downloads, # waiting",
        })
      : t`Downloads`;
  }
  const share = percentLabel(percent(runs[0].progress) / 100);
  if (waiting === 0) {
    return plural(running, {
      one: `Downloads, # running, ${share}`,
      other: `Downloads, # running, ${share}`,
    });
  }
  return t`Downloads, ${plural(running, {
    one: "# running",
    other: "# running",
  })}, ${plural(waiting, {
    one: "# waiting",
    other: "# waiting",
  })}, ${share}`;
}
