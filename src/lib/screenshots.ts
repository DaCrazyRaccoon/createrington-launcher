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

export function saveScreenshot(
  instance: string,
  name: string,
  dataUrl: string,
): Promise<string> {
  const image = dataUrl.slice(dataUrl.indexOf(",") + 1);
  return invoke<string>("screenshot_save", { instance, name, image });
}

export function saveVideo(name: string, video: Blob): Promise<string> {
  return new Promise<string>((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => {
      const url = String(reader.result);
      resolve(url.slice(url.indexOf(",") + 1));
    };
    reader.onerror = () =>
      reject(reader.error ?? new Error("unreadable video"));
    reader.readAsDataURL(video);
  }).then((encoded) => invoke<string>("video_save", { name, video: encoded }));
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
