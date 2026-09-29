import { invoke } from "@tauri-apps/api/core";

export interface LauncherInfo {
  version: string;
  apiBaseUrl: string;
}

export function getLauncherInfo(): Promise<LauncherInfo> {
  return invoke<LauncherInfo>("launcher_info");
}
