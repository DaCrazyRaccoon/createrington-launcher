import { i18n, type MessageDescriptor } from "@lingui/core";
import { msg, plural, t } from "@lingui/core/macro";
import {
  isMember,
  type AuthFailure,
  type Membership,
  type Profile,
} from "./auth";
import type { Crash } from "./crash";
import type { CurseforgeAccess } from "./curseforge";
import { isFailure, retryAtOf } from "./failure";
import { numberLabel } from "./format";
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

const UNKNOWN_FAILURES: Record<Retry, MessageDescriptor> = {
  action: msg`Could not start the game.`,
  release: msg`Could not install the release.`,
  repair: msg`Could not check the game files.`,
  remove: msg`Could not remove the instance.`,
  check: msg`Could not check the instance.`,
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
      message: known?.message ?? i18n._(UNKNOWN_FAILURES[retry]),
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

const STEP_LABELS: Record<Step, MessageDescriptor> = {
  verify: msg`Checking`,
  prepare: msg`Preparing`,
  java: msg`Downloading`,
  minecraft: msg`Downloading`,
  loader: msg`Installing`,
  pack: msg`Downloading`,
  remove: msg`Removing`,
  content: msg`Downloading`,
  import: msg`Copying`,
};

const WAITING_LABELS: Record<Waiting, MessageDescriptor> = {
  modpack: msg`Waiting for another instance`,
  launcher: msg`Waiting for another launcher`,
};

const ACTION_LABELS: Record<PackAction, MessageDescriptor> = {
  install: msg`Install`,
  update: msg({ message: "Update", comment: "Button: updates the modpack" }),
  play: msg`Play`,
};

const BUSY_LABELS: Record<Purpose, MessageDescriptor> = {
  install: msg`Installing`,
  update: msg`Updating`,
  play: msg`Starting`,
  repair: msg`Repairing`,
  remove: msg`Removing`,
  content: msg`Installing`,
};

const REFUSAL_LABELS: Record<Exclude<Refusal, null>, MessageDescriptor> = {
  apply: msg`Apply to join`,
  banned: msg({
    message: "Unavailable",
    context: "Main button",
    comment: "Main button of a modpack that a banned account cannot install",
  }),
};

export const BANNED_HINT = msg`This account is banned from Createrington`;
export const PLAYING_HINT = msg`The game is running`;
export const BUSY_HINT = msg`The launcher is busy`;
const BACKING_UP = msg`Backing up`;
const COPYING = msg`Copying`;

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
  if (activity.purpose) return i18n._(BUSY_LABELS[activity.purpose]);
  const step = activity.current?.step;
  if (step === "import") return i18n._(COPYING);
  return i18n._(BUSY_LABELS[step === "remove" ? "remove" : "install"]);
}

export function buttonLabel(
  activity: Activity,
  pack: PackState | null,
  refusal: Refusal = null,
) {
  if (activity.status === "installing") return busyLabel(activity);
  if (activity.status === "playing") {
    return activity.backingUp ? i18n._(BACKING_UP) : t`Stop`;
  }
  if (refusal) return i18n._(REFUSAL_LABELS[refusal]);
  return i18n._(ACTION_LABELS[actionOf(pack)]);
}

export function summary(activity: Activity, pack: PackState | null): string {
  if (activity.status === "installing") return busyLabel(activity);
  if (activity.status === "playing") {
    return activity.backingUp ? i18n._(BACKING_UP) : t`Running`;
  }
  if (!pack) return "";
  if (pack.action === "install") return t`Not installed`;
  if (pack.action === "update") return t`Update available`;
  if (pack.kept) {
    const version = pack.installed ?? "";
    return t`Pinned to ${version}`;
  }
  if (pack.behind) return t`Update available`;
  return pack.latest ? t`Up to date` : t`Installed`;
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
  if (current?.waiting) {
    return labelOnly(i18n._(WAITING_LABELS[current.waiting]));
  }
  if (!current?.step) return labelOnly(i18n._(STEP_LABELS.prepare));
  const progress = {
    label: i18n._(STEP_LABELS[current.step]),
    ...current.progress,
  };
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

function filesFigure(progress: InstallProgress): string {
  const done = numberLabel(progress.filesDone);
  const files = progress.filesTotal;
  return plural(files, {
    one: `${done} of # file`,
    other: `${done} of # files`,
  });
}

function sizeFigure(progress: InstallProgress): string {
  const done = numberLabel(megabytes(progress.done));
  const total = numberLabel(megabytes(progress.total));
  return t`${done} of ${total} MB`;
}

export function progressFigures(progress: InstallProgress): string | null {
  const files = progress.filesTotal > 0 ? filesFigure(progress) : null;
  const size = progress.total > 0 ? sizeFigure(progress) : null;
  if (files && size) return t`${files} · ${size}`;
  return files ?? size;
}

export function percent(progress: InstallProgress): number {
  if (progress.measuring) return 0;
  return progress.total > 0
    ? Math.min(100, Math.floor((progress.done / progress.total) * 100))
    : 0;
}
