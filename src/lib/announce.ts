import { percent, type InstallProgress } from "./mainAction";
import type { UpdateDownload } from "./update";

export const REPEAT_MS = 10_000;

export interface Spoken {
  text: string;
  id: number;
}

export interface Heard {
  stage: string;
  share: number | null;
  at: number;
}

let spoken: Spoken = { text: "", id: 0 };
const listeners = new Set<() => void>();

export function announce(text: string): void {
  spoken = { text, id: spoken.id + 1 };
  listeners.forEach((listener) => listener());
}

export function onSpoken(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

export function lastSpoken(): Spoken {
  return spoken;
}

export function shouldSpeak(
  heard: Heard | null,
  stage: string,
  share: number | null,
  now: number,
): boolean {
  if (!heard || heard.stage !== stage) return true;
  return share !== heard.share && now - heard.at >= REPEAT_MS;
}

export function spokenLine(stage: string, share: number | null): string {
  return share === null ? stage : `${stage}, ${share} percent`;
}

export function actionStage(label: string, progress: InstallProgress): string {
  const step = progress.label.replace(/\.+$/, "");
  if (step.toLowerCase() === label.toLowerCase()) return label;
  return `${label}, ${step.charAt(0).toLowerCase()}${step.slice(1)}`;
}

export function actionShare(progress: InstallProgress): number | null {
  return progress.total > 0 && !progress.measuring ? percent(progress) : null;
}

export function updateStage(progress: UpdateDownload | null): string {
  if (progress?.total != null && progress.downloaded >= progress.total) {
    return "Installing the update";
  }
  return "Downloading the update";
}

export function updateShare(progress: UpdateDownload | null): number | null {
  if (!progress?.total || progress.downloaded >= progress.total) return null;
  return Math.floor((progress.downloaded / progress.total) * 100);
}
