import { invoke } from "./invoke";

export function openLink(url: string): Promise<void> {
  return invoke<void>("link_open", { url });
}

export function openPage(url: string) {
  openLink(url).catch(() => undefined);
}
