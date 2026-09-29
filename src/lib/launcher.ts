import { invoke } from "@tauri-apps/api/core";

export interface LauncherInfo {
  version: string;
  channel: "dev" | "staging" | "production";
  apiBaseUrl: string;
}

export function getLauncherInfo(): Promise<LauncherInfo> {
  return invoke<LauncherInfo>("launcher_info");
}
