import type { ScreenshotRow } from "./generated/ScreenshotRow";
import { invokeFor } from "./instances";
import { invoke, invokeBytes } from "./invoke";

export type { ScreenshotRow };

const VIDEO_NAME_HEADER = "x-video-name";

export function listScreenshots(instance: string): Promise<ScreenshotRow[]> {
  return invokeFor<ScreenshotRow[]>("screenshots_list", instance);
}

export function deleteScreenshot(
  instance: string,
  name: string,
): Promise<void> {
  return invokeFor<void>("screenshot_delete", instance, { name });
}

export function copyScreenshot(instance: string, name: string): Promise<void> {
  return invokeFor<void>("screenshot_copy", instance, { name });
}

export function revealScreenshot(
  instance: string,
  name: string,
): Promise<void> {
  return invokeFor<void>("screenshot_reveal", instance, { name });
}

export function openScreenshotsFolder(instance: string): Promise<void> {
  return invokeFor<void>("screenshots_folder_open", instance);
}

export function saveScreenshot(
  instance: string,
  name: string,
  dataUrl: string,
): Promise<string> {
  const image = dataUrl.slice(dataUrl.indexOf(",") + 1);
  return invokeFor<string>("screenshot_save", instance, { name, image });
}

export async function saveVideo(name: string, video: Blob): Promise<string> {
  const bytes = new Uint8Array(await video.arrayBuffer());
  return invokeBytes<string>("video_save", bytes, {
    // A header holds Latin-1 only: a schematic named in another script could not be sent.
    [VIDEO_NAME_HEADER]: encodeURIComponent(name),
  });
}

export function revealVideo(name: string): Promise<void> {
  return invoke<void>("video_reveal", { name });
}

export function captureName(subject: string, at: Date): string {
  const two = (part: number) => String(part).padStart(2, "0");
  const day = `${at.getFullYear()}-${two(at.getMonth() + 1)}-${two(at.getDate())}`;
  const time = `${two(at.getHours())}.${two(at.getMinutes())}.${two(at.getSeconds())}`;
  return `${subject} ${day}_${time}`;
}

export function dateOf(screenshot: ScreenshotRow): Date {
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
