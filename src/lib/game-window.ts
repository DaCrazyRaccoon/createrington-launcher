import { i18n, type MessageDescriptor } from "@lingui/core";
import { msg } from "@lingui/core/macro";
import type { GameWindowSettings } from "./generated/GameWindowSettings";
import type { LauncherValues } from "./generated/LauncherValues";
import type { WhilePlaying } from "./generated/WhilePlaying";
import type { WindowSize } from "./generated/WindowSize";

export type { GameWindowSettings, WhilePlaying, WindowSize };

export const GAMES_OWN_SIZE: WindowSize = { width: 854, height: 480 };

export const WHILE_PLAYING: {
  value: WhilePlaying;
  label: MessageDescriptor;
}[] = [
  {
    value: "open",
    label: msg({
      message: "Keep open",
      comment: "What the launcher does while the game runs: stays open",
    }),
  },
  {
    value: "minimised",
    label: msg({
      message: "Minimize",
      comment: "What the launcher does while the game runs: minimizes itself",
    }),
  },
  {
    value: "closed",
    label: msg({
      message: "Close",
      comment: "What the launcher does while the game runs: closes itself",
    }),
  },
];

export const SIZE_NOT_WHOLE = msg`Width and height must be whole numbers.`;

export const SIZE_HINT = msg`Size the game opens with`;
const SIZE_HINT_FULLSCREEN = msg`Size after leaving fullscreen`;

export function sizeHintOf(fullscreen: boolean): string {
  return i18n._(fullscreen ? SIZE_HINT_FULLSCREEN : SIZE_HINT);
}

export function isGamesOwnSize(size: WindowSize): boolean {
  return (
    size.width === GAMES_OWN_SIZE.width && size.height === GAMES_OWN_SIZE.height
  );
}

export function sizeText(size: WindowSize): string {
  return `${size.width} × ${size.height}`;
}

export function sizeFields(size: WindowSize | null): {
  width: string;
  height: string;
} {
  return {
    width: size ? String(size.width) : "",
    height: size ? String(size.height) : "",
  };
}

function wholeNumber(text: string): number | null {
  const trimmed = text.trim();
  return /^\d{1,6}$/.test(trimmed) ? Number(trimmed) : null;
}

export function parseSize(width: string, height: string): WindowSize | null {
  const parsedWidth = wholeNumber(width);
  const parsedHeight = wholeNumber(height);
  if (parsedWidth === null || parsedHeight === null) return null;
  return { width: parsedWidth, height: parsedHeight };
}

export function launcherWindowKey(
  launcher: Pick<LauncherValues, "windowSize" | "windowSizeOn" | "fullscreen">,
): string {
  return [
    launcher.windowSizeOn && launcher.windowSize
      ? sizeText(launcher.windowSize)
      : "",
    launcher.fullscreen ? "fullscreen" : "",
  ].join("\n");
}
