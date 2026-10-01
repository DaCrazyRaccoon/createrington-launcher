import { invoke } from "@tauri-apps/api/core";

export function openLogFolder(): Promise<void> {
  return invoke<void>("logs_open");
}
