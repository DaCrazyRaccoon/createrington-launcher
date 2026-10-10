import { invokeFor } from "./instances";
import { invoke } from "./invoke";

export function openLogFolder(): Promise<void> {
  return invoke<void>("logs_open");
}

export function shareGameLog(instance: string): Promise<string> {
  return invokeFor<string>("log_share", instance);
}
