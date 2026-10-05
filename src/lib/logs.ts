import { invoke } from "@tauri-apps/api/core";

export function openLogFolder(): Promise<void> {
  return invoke<void>("logs_open");
}

export function shareGameLog(instance: string): Promise<string> {
  return invoke<string>("log_share", { instance });
}
