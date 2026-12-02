import type { KeyPress } from "./viewer-keys";

export interface BrowserKeyPress extends KeyPress {
  code: string;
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
const COMMAND_LETTERS = new Set(["r", "p", "s", "f", "g"]);
const COMMAND_SHIFT_LETTERS = new Set(["i", "j", "c"]);

function hasLetter(press: BrowserKeyPress, letters: Set<string>): boolean {
  const typed = press.key.toLowerCase();
  const physical = press.code.startsWith("Key")
    ? press.code.slice(3).toLowerCase()
    : "";
  return letters.has(typed) || letters.has(physical);
}

export function isBrowserKey(press: BrowserKeyPress): boolean {
  if (PLAIN_KEYS.has(press.key)) return true;
  if (!(press.ctrlKey || press.metaKey) || press.altKey) return false;
  if (hasLetter(press, COMMAND_LETTERS)) return true;
  return press.shiftKey && hasLetter(press, COMMAND_SHIFT_LETTERS);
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
