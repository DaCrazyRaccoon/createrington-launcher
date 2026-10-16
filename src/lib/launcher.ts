import type { Page } from "../hooks/use-navigation";
import { invoke } from "./invoke";

export interface LauncherInfo {
  version: string;
  channel: "dev" | "staging" | "production";
  apiBaseUrl: string;
}

export function getLauncherInfo(): Promise<LauncherInfo> {
  return invoke<LauncherInfo>("launcher_info");
}

export function openApplyPage(): Promise<void> {
  return invoke<void>("apply_open");
}

export function getDiscordPresence(): Promise<boolean> {
  return invoke<boolean>("discord_presence_get");
}

export function setDiscordPresence(on: boolean): Promise<boolean> {
  return invoke<boolean>("discord_presence_set", { on });
}

let reported: Promise<unknown> = Promise.resolve();

function inOrder<T>(report: () => Promise<T>): Promise<T> {
  const sent = reported.then(report);
  reported = sent.catch(() => undefined);
  return sent;
}

export function reportPage(instance: string | null, page: Page): Promise<void> {
  return inOrder(() => invoke<void>("presence_page", { instance, page }));
}

export function reportNoPage(): Promise<void> {
  return inOrder(() => invoke<void>("presence_leave"));
}
