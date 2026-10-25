import type { ScreenshotRow } from "./generated/ScreenshotRow";
import { invoke } from "./invoke";

export type { ScreenshotRow };

export function listScreenshots(instance: string): Promise<ScreenshotRow[]> {
  return invoke<ScreenshotRow[]>("screenshots_list", { instance });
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

export function takenAt(screenshot: ScreenshotRow): Date {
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
