import type { Crash } from "./crash";
import type {
  InstallStatus,
  InstallStep,
  InstallWaiting,
  ManualFile,
  PackAction,
  PackState,
} from "./install";

export type Purpose = PackAction | "repair" | "remove" | "content";

export type Activity =
  | { status: "idle" }
  | {
      status: "installing";
      purpose: Purpose | null;
      current: InstallStatus | null;
      joined: boolean;
      watchedMs: number;
    }
  | { status: "playing"; joined: boolean };

export type Retry = "action" | "release" | "repair" | "remove" | "check";

export type OpenIntent = "open" | "run" | "install";

export function runsOn(intent: OpenIntent, action: PackAction): boolean {
  return intent === "run" || (intent === "install" && action === "install");
}

export interface Finished {
  purpose: Exclude<Purpose, "play" | "content"> | "check";
  version: string | null;
  replaced: string[];
}

export type Outcome =
  | ({ kind: "crashed" } & Crash)
  | { kind: "failed"; message: string; retry: Retry; manual: ManualFile[] };

export interface InstallProgress {
  label: string;
  done: number;
  total: number;
}

export interface PackLine {
  title: string;
  text: string;
}

const STEP_LABELS: Record<InstallStep, string> = {
  verify: "Checking...",
  java: "Downloading...",
  minecraft: "Downloading...",
  loader: "Installing...",
  pack: "Downloading...",
  remove: "Removing...",
  content: "Downloading...",
};

const WAITING_LABELS: Record<InstallWaiting, string> = {
  modpack: "Waiting for another modpack to finish",
  launcher: "Waiting for another launcher to finish",
};

const ACTION_LABELS: Record<PackAction, string> = {
  install: "Install",
  update: "Update",
  play: "Play",
};

const BUSY_LABELS: Record<Purpose, string> = {
  install: "Installing",
  update: "Updating",
  play: "Starting",
  repair: "Repairing",
  remove: "Removing",
  content: "Installing",
};

const BYTES_PER_MB = 1_000_000;
const PLAY_CHECK_GRACE_MS = 1000;

export function actionOf(pack: PackState | null): PackAction {
  return pack?.action ?? "play";
}

function busyLabel(activity: Extract<Activity, { status: "installing" }>) {
  const joinedPurpose =
    activity.current?.step === "remove" ? "remove" : "install";
  return BUSY_LABELS[activity.purpose ?? joinedPurpose];
}

export function buttonLabel(activity: Activity, pack: PackState | null) {
  if (activity.status === "installing") return busyLabel(activity);
  if (activity.status === "playing") return "Stop";
  return ACTION_LABELS[actionOf(pack)];
}

export function summary(activity: Activity, pack: PackState | null): string {
  if (activity.status === "installing") return busyLabel(activity);
  if (activity.status === "playing") return "Running";
  if (!pack) return "";
  if (pack.action === "install") return "Not installed";
  if (pack.action === "update") return "Update ready";
  if (pack.kept) return `Kept on ${pack.installed}`;
  return pack.latest ? "Up to date" : "Installed";
}

export function packLine(activity: Activity, pack: PackState | null): PackLine {
  const text = summary(activity, pack);
  if (!pack) return { title: "Modpack", text };
  if (pack.action === "update" && activity.status === "idle") {
    return {
      title: `Modpack ${pack.latest} is out`,
      text: `You have ${pack.installed}`,
    };
  }
  if (pack.kept && activity.status === "idle") {
    return {
      title: `Modpack ${pack.installed}`,
      text: pack.latest ? `Kept, ${pack.latest} is the newest` : "Kept",
    };
  }
  const release = pack.installed ?? pack.latest;
  return { title: release ? `Modpack ${release}` : "Modpack", text };
}

export function installProgress(activity: Activity): InstallProgress | null {
  if (activity.status !== "installing") return null;
  return statusProgress(activity.current);
}

export function statusProgress(current: InstallStatus | null): InstallProgress {
  if (current?.waiting) {
    return { label: WAITING_LABELS[current.waiting], done: 0, total: 0 };
  }
  if (!current?.step) return { label: "Preparing...", done: 0, total: 0 };
  return { label: STEP_LABELS[current.step], ...current.progress };
}

function isQuickCheckBeforePlay(
  activity: Extract<Activity, { status: "installing" }>,
): boolean {
  const current = activity.current;
  return (
    activity.purpose === "play" &&
    !current?.step &&
    !current?.waiting &&
    activity.watchedMs < PLAY_CHECK_GRACE_MS
  );
}

export function canCancel(activity: Activity): boolean {
  if (activity.status !== "installing") return false;
  if (!activity.current?.cancellable) return false;
  return !isQuickCheckBeforePlay(activity);
}

export function locksContent(activity: Activity): boolean {
  if (activity.status === "idle") return false;
  return activity.status === "playing" || activity.purpose !== "content";
}

export function isWorking(activity: Activity): boolean {
  return activity.status === "installing" && !isQuickCheckBeforePlay(activity);
}

export function megabytes(bytes: number): number {
  return Math.round(bytes / BYTES_PER_MB);
}

export function percent(progress: InstallProgress): number {
  return progress.total > 0
    ? Math.min(100, Math.floor((progress.done / progress.total) * 100))
    : 0;
}
