import { invoke } from "@tauri-apps/api/core";

export function checkForUpdate(): Promise<string | null> {
  return invoke<string | null>("update_check");
}

export function installUpdate(): Promise<void> {
  return invoke<void>("update_install");
}
