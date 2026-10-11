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

export function reportPage(instance: string, page: Page): Promise<void> {
  return invoke<void>("presence_page", { instance, page });
}
