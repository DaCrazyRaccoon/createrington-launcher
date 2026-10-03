import { invoke } from "@tauri-apps/api/core";

export type InstallStep = "java" | "minecraft" | "loader";

export interface InstallStatus {
  running: boolean;
  step: InstallStep | null;
  waiting: boolean;
  progress: { done: number; total: number };
}

export type InstallFailureKind =
  | "in-progress"
  | "network"
  | "service"
  | "mismatch"
  | "response"
  | "unknown-version"
  | "unsupported-version"
  | "no-runtime"
  | "unknown-loader"
  | "loader-mismatch"
  | "unsupported-loader"
  | "processor"
  | "disk"
  | "stopped";

export interface InstallFailure {
  kind: InstallFailureKind;
  message: string;
}

export function startInstall(): Promise<void> {
  return invoke<void>("install_start");
}

export function getInstallStatus(): Promise<InstallStatus> {
  return invoke<InstallStatus>("install_status");
}
