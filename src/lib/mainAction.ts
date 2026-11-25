import {
  isMember,
  type AuthFailure,
  type Membership,
  type Profile,
} from "./auth";
import type { Crash } from "./crash";
import type { CurseforgeAccess } from "./curseforge";
import { isFailure, retryAtOf } from "./failure";
import type { GameFailure } from "./game";
import type { HookFailure } from "./hooks";
import type {
  InstallFailure,
  InstallOutcome,
  InstallStatus,
  ManualFile,
  PackAction,
  PackState,
  ProgressSnapshot,
  Step,
  Waiting,
} from "./install";
import type { Origin } from "./instances";

export type Purpose = PackAction | "repair" | "remove" | "content";

export type Refusal = "apply" | "banned" | null;

export type Activity =
  | { status: "idle" }
  | {
      status: "installing";
      purpose: Purpose | null;
      current: InstallStatus | null;
      joined: boolean;
      watchedMs: number;
    }
  | { status: "playing"; joined: boolean; backingUp: boolean };

export const IDLE: Activity = { status: "idle" };

export function installing(
  purpose: Purpose | null,
  joined: boolean,
  current: InstallStatus | null = null,
): Activity {
  return { status: "installing", purpose, current, joined, watchedMs: 0 };
}

export function playing(joined: boolean): Activity {
  return { status: "playing", joined, backingUp: false };
}

export type Retry = "action" | "release" | "repair" | "remove" | "check";

export type OpenIntent = "open" | "run" | "install";

export function runsAtOnce(intent: OpenIntent, action: PackAction): boolean {
  return intent === "run" || (intent === "install" && action === "install");
}

export interface Finished {
  purpose: Exclude<Purpose, "play" | "content"> | "check";
  version: string | null;
  replaced: string[];
}

export type Outcome =
  | ({ kind: "crashed" } & Crash)
  | { kind: "hook"; failure: HookFailure }
  | {
      kind: "failed";
      message: string;
      retry: Retry;
      manual: ManualFile[];
      retryAt: number | null;
    };

export type Ran = Exclude<Finished["purpose"], "check">;

export function replacedNames(outcome: InstallOutcome): string[] {
  return outcome.replaced.map((replaced) => replaced.name);
}

export function finishedOf(
  purpose: Ran,
  outcome: InstallOutcome | null,
  state: PackState | null,
): Finished | null {
  if (outcome === null) return { purpose, version: null, replaced: [] };
  if (state === null) return null;
  return {
    purpose,
    version: state.installed,
    replaced: replacedNames(outcome),
  };
}

export interface AfterFailure {
  activity: Activity | null;
  outcome: Outcome | null;
  refused: AuthFailure | null;
}

const UNKNOWN_FAILURES: Record<Retry, string> = {
  action: "The game could not be started.",
  release: "The release could not be installed.",
  repair: "The game files could not be checked.",
  remove: "The instance could not be removed.",
  check: "The instance could not be checked.",
};

function manualFilesOf(error: unknown): ManualFile[] {
  return isFailure<InstallFailure>(error) && error.kind === "manual-files"
    ? (error.manual ?? [])
    : [];
}

export function afterFailure(
  error: unknown,
  retry: Retry,
  now = Date.now(),
): AfterFailure {
  const started = retry !== "check";
  const rests: AfterFailure = {
    activity: started ? IDLE : null,
    outcome: null,
    refused: null,
  };
  const known = isFailure<GameFailure>(error) ? error : null;
  if (known?.kind === "unknown-instance") return rests;
  if (started && known?.kind === "cancelled") return rests;
  if (started && known?.kind === "in-progress") {
    return { ...rests, activity: installing(null, true) };
  }
  if (started && known?.kind === "already-running") {
    return { ...rests, activity: playing(true) };
  }
  if (known?.kind === "signed-out") {
    return {
      ...rests,
      refused: { kind: "session-expired", message: known.message },
    };
  }
  if (known?.kind === "hook" && known.hook) {
    return { ...rests, outcome: { kind: "hook", failure: known.hook } };
  }
  const removedInPart = known?.kind === "remove";
  return {
    ...rests,
    outcome: {
      kind: "failed",
      message: known?.message ?? UNKNOWN_FAILURES[retry],
      retry: retry === "remove" && !removedInPart ? "check" : retry,
      manual: manualFilesOf(error),
      retryAt: retryAtOf(error, now),
    },
  };
}

export function retryOf(outcome: Outcome | null): Retry | null {
  if (outcome?.kind === "hook") return "action";
  return outcome?.kind === "failed" ? outcome.retry : null;
}

export interface InstallProgress extends ProgressSnapshot {
  label: string;
  measuring?: boolean;
}

export function labelOnly(label: string): InstallProgress {
  return { label, done: 0, total: 0, filesDone: 0, filesTotal: 0 };
}

const STEP_LABELS: Record<Step, string> = {
  verify: "Checking...",
  prepare: "Preparing...",
  java: "Downloading...",
  minecraft: "Downloading...",
  loader: "Installing...",
  pack: "Downloading...",
  remove: "Removing...",
  content: "Downloading...",
  import: "Copying...",
};

const WAITING_LABELS: Record<Waiting, string> = {
  modpack: "Waiting for another instance to finish",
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

const REFUSAL_LABELS: Record<Exclude<Refusal, null>, string> = {
  apply: "Apply to join",
  banned: "Not available",
};

export const BANNED_HINT = "This player is banned from Createrington";
export const PLAYING_HINT = "The game is running";
export const BUSY_HINT = "The launcher is busy";
const BACKING_UP = "Backing up";
const COPYING = "Copying";

const BYTES_PER_MB = 1_000_000;
const PLAY_CHECK_GRACE_MS = 1000;

export function actionOf(pack: PackState | null): PackAction {
  return pack?.action ?? "play";
}

export function settled(state: PackState, before: PackState | null): PackState {
  if (state.latest !== null || !before) return state;
  const known = before.latest === state.installed || state.kept;
  return known ? { ...state, latest: before.latest } : state;
}

export function canAskSite(
  origin: Origin,
  profile: Pick<Profile, "membership" | "appReachable">,
  curseforge: CurseforgeAccess | null,
): boolean {
  switch (origin.source) {
    case "createrington":
      return profile.appReachable && isMember(profile.membership);
    case "curseforge":
      return (
        curseforge === "key" || (curseforge === "app" && profile.appReachable)
      );
    case "modrinth":
    case "custom":
      return true;
  }
}

export function refusalOf(
  ours: boolean,
  membership: Membership,
  action: PackAction,
): Refusal {
  if (!ours || action === "play") return null;
  if (membership === "not-a-member") return "apply";
  if (membership === "banned") return "banned";
  return null;
}

function busyLabel(activity: Extract<Activity, { status: "installing" }>) {
  if (activity.purpose) return BUSY_LABELS[activity.purpose];
  const step = activity.current?.step;
  if (step === "import") return COPYING;
  return BUSY_LABELS[step === "remove" ? "remove" : "install"];
}

export function buttonLabel(
  activity: Activity,
  pack: PackState | null,
  refusal: Refusal = null,
) {
  if (activity.status === "installing") return busyLabel(activity);
  if (activity.status === "playing") {
    return activity.backingUp ? BACKING_UP : "Stop";
  }
  if (refusal) return REFUSAL_LABELS[refusal];
  return ACTION_LABELS[actionOf(pack)];
}

export function summary(activity: Activity, pack: PackState | null): string {
  if (activity.status === "installing") return busyLabel(activity);
  if (activity.status === "playing") {
    return activity.backingUp ? BACKING_UP : "Running";
  }
  if (!pack) return "";
  if (pack.action === "install") return "Not installed";
  if (pack.action === "update") return "Update ready";
  if (pack.kept) return `Kept on ${pack.installed}`;
  if (pack.behind) return "Update available";
  return pack.latest ? "Up to date" : "Installed";
}

export function shownStatusOf(
  before: InstallStatus | null,
  now: InstallStatus,
): InstallStatus {
  if (now.running || before === null) return now;
  return { ...before, running: false, cancellable: false };
}

export function installProgress(activity: Activity): InstallProgress | null {
  if (activity.status !== "installing") return null;
  return statusProgress(activity.current);
}

export function statusProgress(current: InstallStatus | null): InstallProgress {
  if (current?.waiting) return labelOnly(WAITING_LABELS[current.waiting]);
  if (!current?.step) return labelOnly("Preparing...");
  const progress = { label: STEP_LABELS[current.step], ...current.progress };
  return current.step === "prepare"
    ? { ...progress, measuring: true }
    : progress;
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

export function progressFigures(progress: InstallProgress): string | null {
  const figures: string[] = [];
  if (progress.filesTotal > 0) {
    figures.push(`${progress.filesDone} of ${progress.filesTotal} files`);
  }
  if (progress.total > 0) {
    figures.push(
      `${megabytes(progress.done)} of ${megabytes(progress.total)} MB`,
    );
  }
  return figures.length > 0 ? figures.join(" · ") : null;
}

export function percent(progress: InstallProgress): number {
  if (progress.measuring) return 0;
  return progress.total > 0
    ? Math.min(100, Math.floor((progress.done / progress.total) * 100))
    : 0;
}
