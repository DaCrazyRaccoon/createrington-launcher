import type { LauncherValues } from "./generated/LauncherValues";
import type { Notice } from "./generated/Notice";
import { invoke } from "./invoke";

export type { Notice };

export type WantedNotices = Record<Notice, boolean>;

const EVERY_NOTICE: WantedNotices = {
  finished: true,
  update: true,
  crash: true,
  failure: true,
};

let wanted = EVERY_NOTICE;

export function wantedNotices(stored: LauncherValues): WantedNotices {
  return {
    finished: stored.finishedNotifications,
    update: stored.updateNotifications,
    crash: stored.crashNotifications,
    failure: stored.failureNotifications,
  };
}

export function setWantedNotices(next: WantedNotices): void {
  wanted = next;
}

export function wantsNotice(notice: Notice): boolean {
  return wanted[notice];
}

export function noticeOnDesktop(notice: Notice, body: string): Promise<void> {
  return invoke<void>("notice_desktop", { notice, body });
}
