import { invoke } from "@tauri-apps/api/core";

export function openLink(url: string): Promise<void> {
  return invoke<void>("link_open", { url });
}
