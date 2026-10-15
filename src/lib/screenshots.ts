import { invoke } from "./invoke";

export interface Taken {
  year: number;
  month: number;
  day: number;
  hour: number;
  minute: number;
  second: number;
}

export interface Screenshot {
  name: string;
  taken: Taken | null;
  modifiedAt: number;
  bytes: number;
  thumbnailUrl: string;
  url: string;
}

export type ScreenshotsFailureKind =
  | "folder"
  | "unknown-screenshot"
  | "read"
  | "decode"
  | "delete"
  | "clipboard"
  | "unknown-instance";

export interface ScreenshotsFailure {
  kind: ScreenshotsFailureKind;
  message: string;
}

export function listScreenshots(instance: string): Promise<Screenshot[]> {
  return invoke<Screenshot[]>("screenshots_list", { instance });
}

export function deleteScreenshot(
  instance: string,
  name: string,
): Promise<void> {
  return invoke<void>("screenshot_delete", { instance, name });
}

export function copyScreenshot(instance: string, name: string): Promise<void> {
  return invoke<void>("screenshot_copy", { instance, name });
}

export function revealScreenshot(
  instance: string,
  name: string,
): Promise<void> {
  return invoke<void>("screenshot_reveal", { instance, name });
}

export function openScreenshotsFolder(instance: string): Promise<void> {
  return invoke<void>("screenshots_folder_open", { instance });
}

export function takenAt(screenshot: Screenshot): Date {
  const { taken } = screenshot;
  if (taken === null) return new Date(screenshot.modifiedAt * 1000);
  return new Date(
    taken.year,
    taken.month - 1,
    taken.day,
    taken.hour,
    taken.minute,
    taken.second,
  );
}
