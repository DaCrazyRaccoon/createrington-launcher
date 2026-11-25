import type { Theme } from "./generated/Theme";
import { listenerSet } from "./listeners";

export type { Theme };

export type Look = "dark" | "oled" | "light";

const DARK_CLASS = "dark";
const OLED_CLASS = "oled";
const SYSTEM_QUERY = "(prefers-color-scheme: dark)";
const THEMES: Theme[] = ["dark", "oled", "light", "system"];

let chosen: Theme = "dark";
let system: MediaQueryList | null = null;
let look: Look = "dark";
const listeners = listenerSet();

export function lookOf(choice: Theme, systemDark: boolean): Look {
  if (choice === "oled") return "oled";
  if (choice === "dark" || (choice === "system" && systemDark)) return "dark";
  return "light";
}

function apply() {
  const next = lookOf(chosen, system?.matches ?? true);
  const classes = document.documentElement.classList;
  classes.toggle(DARK_CLASS, next !== "light");
  classes.toggle(OLED_CLASS, next === "oled");
  if (next === look) return;
  look = next;
  listeners.tell();
}

export function onThemeChange(listener: () => void): () => void {
  return listeners.add(listener);
}

export function isDarkNow(): boolean {
  return look !== "light";
}

export function lookNow(): Look {
  return look;
}

export function followSystemTheme() {
  const marked = THEMES.find(
    (theme) => theme === document.documentElement.dataset.themeChoice,
  );
  if (marked) chosen = marked;
  system = window.matchMedia(SYSTEM_QUERY);
  system.addEventListener("change", apply);
  apply();
}

export function chooseTheme(choice: Theme) {
  chosen = choice;
  apply();
}
