import type { KeyPress } from "./viewerKeys";

export interface BrowserKeyPress extends KeyPress {
  shiftKey: boolean;
}

const TEXT_FIELDS = [
  "textarea",
  "[contenteditable]:not([contenteditable='false'])",
  "input:not([type])",
  ...["text", "search", "email", "url", "password", "number", "tel"].map(
    (type) => `input[type='${type}']`,
  ),
].join(", ");

const PLAIN_KEYS = new Set(["F3", "F5", "F7", "F12"]);
const COMMAND_KEYS = new Set(["r", "p", "s", "f", "g"]);
const COMMAND_SHIFT_KEYS = new Set(["i", "j", "c"]);

export function isBrowserKey(press: BrowserKeyPress): boolean {
  if (PLAIN_KEYS.has(press.key)) return true;
  if (!(press.ctrlKey || press.metaKey) || press.altKey) return false;
  const key = press.key.toLowerCase();
  if (COMMAND_KEYS.has(key)) return true;
  return press.shiftKey && COMMAND_SHIFT_KEYS.has(key);
}

export function keepsNativeMenu(target: EventTarget | null): boolean {
  return target instanceof Element && target.closest(TEXT_FIELDS) !== null;
}

export function guardAgainstBrowser(target: Window = window): () => void {
  const onMenu = (event: MouseEvent) => {
    if (!keepsNativeMenu(event.target)) event.preventDefault();
  };
  const onKey = (event: KeyboardEvent) => {
    if (isBrowserKey(event)) event.preventDefault();
  };
  target.addEventListener("contextmenu", onMenu);
  target.addEventListener("keydown", onKey);
  return () => {
    target.removeEventListener("contextmenu", onMenu);
    target.removeEventListener("keydown", onKey);
  };
}
