import type { ContentFolder } from "./contents";
import { invokeFor, invokeInTurn, stopWaitingRuns } from "./instances";

export type InstallStep =
  "verify" | "java" | "minecraft" | "loader" | "pack" | "remove" | "content";

export type InstallWaiting = "modpack" | "launcher";

export interface InstallStatus {
  running: boolean;
  step: InstallStep | null;
  waiting: InstallWaiting | null;
  cancellable: boolean;
  progress: { done: number; total: number };
}

export type InstallFailureKind =
  | "in-progress"
  | "cancelled"
  | "network"
  | "service"
  | "mismatch"
  | "download"
  | "refused"
  | "response"
  | "oversized-pack"
  | "unknown-version"
  | "unsupported-version"
  | "no-runtime"
  | "unknown-loader"
  | "loader-mismatch"
  | "unsupported-loader"
  | "processor"
  | "disk"
  | "disk-full"
  | "stopped"
  | "signed-out"
  | "not-a-member"
  | "banned"
  | "curseforge-unavailable"
  | "app-unavailable"
  | "app"
  | "rate-limited"
  | "no-pack"
  | "no-loader"
  | "pack-gone"
  | "not-a-pack"
  | "pack-file-gone"
  | "pack-file"
  | "release-unavailable"
  | "game-running"
  | "repairing"
  | "remove"
  | "manual-files"
  | "pack-files-unresolved"
  | "newer-launcher"
  | "unknown-instance"
  | "update-required";

export interface ManualFile {
  name: string;
  pageUrl: string | null;
  folder: ContentFolder;
}

export interface InstallFailure {
  kind: InstallFailureKind;
  message: string;
  manual?: ManualFile[];
  retryAfter?: number;
}

export interface Replaced {
  name: string;
  path: string;
}

export interface InstallOutcome {
  replaced: Replaced[];
}

export function startInstall(instance: string): Promise<InstallOutcome> {
  return invokeInTurn<InstallOutcome>("install_start", instance);
}

export function installRelease(
  instance: string,
  version: string,
): Promise<InstallOutcome> {
  return invokeInTurn<InstallOutcome>("install_release", instance, { version });
}

export function installNewest(instance: string): Promise<InstallOutcome> {
  return invokeInTurn<InstallOutcome>("install_newest", instance);
}

export function repairInstall(instance: string): Promise<InstallOutcome> {
  return invokeInTurn<InstallOutcome>("install_repair", instance);
}

export function cancelInstall(instance: string): Promise<boolean> {
  stopWaitingRuns(instance);
  return invokeFor<boolean>("install_cancel", instance);
}

export function getInstallStatus(instance: string): Promise<InstallStatus> {
  return invokeFor<InstallStatus>("install_status", instance);
}

export type PackAction = "install" | "update" | "play";

export type LoaderKind = "neoforge" | "forge" | "fabric" | "quilt";

export interface ReleaseGame {
  minecraftVersion: string;
  loader: LoaderKind | null;
  loaderVersion: string | null;
}

export interface PackState {
  action: PackAction;
  installed: string | null;
  latest: string | null;
  kept: boolean;
  behind: boolean;
  game: ReleaseGame | null;
}

export function removePack(instance: string): Promise<void> {
  return invokeInTurn<void>("pack_remove", instance);
}

export function getPackState(
  instance: string,
  askApp: boolean,
): Promise<PackState> {
  return invokeFor<PackState>("pack_state", instance, { askApp });
}
