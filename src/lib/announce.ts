import { t } from "@lingui/core/macro";
import { listenerSet } from "./listeners";
import { percent, type InstallProgress } from "./main-action";
import { isDownloaded, type UpdateDownload } from "./update";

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
const listeners = listenerSet();

export function announce(text: string): void {
  spoken = { text, id: spoken.id + 1 };
  listeners.tell();
}

export function onSpoken(listener: () => void): () => void {
  return listeners.add(listener);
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
  return share === null ? stage : t`${stage}, ${share} percent`;
}

export function actionStage(label: string, progress: InstallProgress): string {
  const shown = progress.label;
  if (shown.toLowerCase() === label.toLowerCase()) return label;
  return t({
    message: `${label}, ${shown}`,
    comment: "Spoken while an instance is busy: the action, then its step",
  });
}

export function actionShare(progress: InstallProgress): number | null {
  return progress.total > 0 && !progress.measuring ? percent(progress) : null;
}

export function updateStage(
  progress: UpdateDownload | null,
  saving = false,
): string {
  if (isDownloaded(progress)) {
    return saving ? t`Saving update` : t`Installing update`;
  }
  return t`Downloading update`;
}

export function updateShare(progress: UpdateDownload | null): number | null {
  if (!progress?.total || isDownloaded(progress)) return null;
  return Math.min(
    100,
    Math.floor((progress.downloaded / progress.total) * 100),
  );
}
