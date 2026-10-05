import { invoke } from "@tauri-apps/api/core";
import { invokeFor } from "./instances";

export function openLogFolder(): Promise<void> {
  return invoke<void>("logs_open");
}

export function shareGameLog(instance: string): Promise<string> {
  return invokeFor<string>("log_share", instance);
}
