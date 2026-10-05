import { invoke } from "@tauri-apps/api/core";

export type InstallStep =
  "verify" | "java" | "minecraft" | "loader" | "pack" | "remove";

export interface InstallStatus {
  running: boolean;
  step: InstallStep | null;
  waiting: boolean;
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
  | "response"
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
  | "app-unavailable"
  | "app"
  | "no-pack"
  | "release-unavailable"
  | "game-running"
  | "remove"
  | "manual-files"
  | "newer-launcher";

export interface InstallFailure {
  kind: InstallFailureKind;
  message: string;
}

export function startInstall(): Promise<void> {
  return invoke<void>("install_start");
}

export function installRelease(version: string): Promise<void> {
  return invoke<void>("install_release", { version });
}

export function installNewest(): Promise<void> {
  return invoke<void>("install_newest");
}

export function repairInstall(): Promise<void> {
  return invoke<void>("install_repair");
}

export function cancelInstall(): Promise<boolean> {
  return invoke<boolean>("install_cancel");
}

export function getInstallStatus(): Promise<InstallStatus> {
  return invoke<InstallStatus>("install_status");
}

export type PackAction = "install" | "update" | "play";

export interface PackState {
  action: PackAction;
  installed: string | null;
  latest: string | null;
  kept: boolean;
}

export function removePack(): Promise<void> {
  return invoke<void>("pack_remove");
}

export function getPackState(askApp: boolean): Promise<PackState> {
  return invoke<PackState>("pack_state", { askApp });
}
