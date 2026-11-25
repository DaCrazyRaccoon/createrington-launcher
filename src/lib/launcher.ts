import type { Channel } from "./generated/Channel";
import type { LastCrash } from "./generated/LastCrash";
import type { LauncherInfo } from "./generated/LauncherInfo";
import type { Page } from "./generated/Page";
import { invoke } from "./invoke";

export type { Channel, LauncherInfo };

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

export function takeLastCrash(): Promise<LastCrash | null> {
  return invoke<LastCrash | null>("crash_last_take");
}

export function launcherCrashText(count: number): string {
  return count > 1
    ? `The launcher closed unexpectedly ${count} times.`
    : "The launcher closed unexpectedly last time.";
}

export function openApplyPage(): Promise<void> {
  return invoke<void>("apply_open");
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
