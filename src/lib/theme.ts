import type { Theme } from "./generated/Theme";

export type { Theme };

const DARK_CLASS = "dark";
const SYSTEM_QUERY = "(prefers-color-scheme: dark)";

let chosen: Theme = "dark";
let system: MediaQueryList | null = null;

export function isDark(choice: Theme, systemDark: boolean): boolean {
  return choice === "dark" || (choice === "system" && systemDark);
}

function apply() {
  document.documentElement.classList.toggle(
    DARK_CLASS,
    isDark(chosen, system?.matches ?? true),
  );
}

export function followSystemTheme() {
  system = window.matchMedia(SYSTEM_QUERY);
  system.addEventListener("change", apply);
  apply();
}

export function chooseTheme(choice: Theme) {
  chosen = choice;
  apply();
}
