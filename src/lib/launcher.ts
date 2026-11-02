import type { Channel } from "./generated/Channel";
import type { LauncherInfo } from "./generated/LauncherInfo";
import type { Page } from "./generated/Page";
import type { ParallelDownloadsSetting } from "./generated/ParallelDownloadsSetting";
import { invoke } from "./invoke";

export type { Channel, LauncherInfo, ParallelDownloadsSetting };

const CHANNEL_NAMES: Record<Channel, string> = {
  dev: "dev",
  staging: "preview",
  production: "production",
};

export function channelName(channel: Channel): string {
  return CHANNEL_NAMES[channel];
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

export function getParallelDownloads(): Promise<ParallelDownloadsSetting> {
  return invoke<ParallelDownloadsSetting>("parallel_downloads_get");
}

export function setParallelDownloads(
  count: number,
): Promise<ParallelDownloadsSetting> {
  return invoke<ParallelDownloadsSetting>("parallel_downloads_set", { count });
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
