import { invokeFor } from "./instances";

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
  | "newer-launcher"
  | "unknown-instance"
  | "update-required";

export interface InstallFailure {
  kind: InstallFailureKind;
  message: string;
}

export function startInstall(instance: string): Promise<void> {
  return invokeFor<void>("install_start", instance);
}

export function installRelease(
  instance: string,
  version: string,
): Promise<void> {
  return invokeFor<void>("install_release", instance, { version });
}

export function installNewest(instance: string): Promise<void> {
  return invokeFor<void>("install_newest", instance);
}

export function repairInstall(instance: string): Promise<void> {
  return invokeFor<void>("install_repair", instance);
}

export function cancelInstall(instance: string): Promise<boolean> {
  return invokeFor<boolean>("install_cancel", instance);
}

export function getInstallStatus(instance: string): Promise<InstallStatus> {
  return invokeFor<InstallStatus>("install_status", instance);
}

export type PackAction = "install" | "update" | "play";

export interface PackState {
  action: PackAction;
  installed: string | null;
  latest: string | null;
  kept: boolean;
}

export function removePack(instance: string): Promise<void> {
  return invokeFor<void>("pack_remove", instance);
}

export function getPackState(
  instance: string,
  askApp: boolean,
): Promise<PackState> {
  return invokeFor<PackState>("pack_state", instance, { askApp });
}
