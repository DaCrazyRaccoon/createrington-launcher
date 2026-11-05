import type { Theme } from "./generated/Theme";

export type { Theme };

const DARK_CLASS = "dark";
const SYSTEM_QUERY = "(prefers-color-scheme: dark)";
const THEMES: Theme[] = ["dark", "light", "system"];

let chosen: Theme = "dark";
let system: MediaQueryList | null = null;
let dark = true;
const listeners = new Set<() => void>();

export function isDark(choice: Theme, systemDark: boolean): boolean {
  return choice === "dark" || (choice === "system" && systemDark);
}

function apply() {
  const next = isDark(chosen, system?.matches ?? true);
  document.documentElement.classList.toggle(DARK_CLASS, next);
  if (next === dark) return;
  dark = next;
  listeners.forEach((listener) => listener());
}

export function onThemeChange(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export function darkNow(): boolean {
  return dark;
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
