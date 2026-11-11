import type { ReduceMotion } from "./generated/ReduceMotion";

const ATTRIBUTE = "data-reduce-motion";
const SYSTEM_QUERY = "(prefers-reduced-motion: reduce)";

let chosen: ReduceMotion = "system";
let system: MediaQueryList | null = null;

export function reducesMotion(
  choice: ReduceMotion,
  systemReduces: boolean,
): boolean {
  return choice === "on" || (choice === "system" && systemReduces);
}

function apply() {
  document.documentElement.toggleAttribute(
    ATTRIBUTE,
    reducesMotion(chosen, system?.matches ?? false),
  );
}

export function followSystemMotion() {
  system = window.matchMedia(SYSTEM_QUERY);
  system.addEventListener("change", apply);
  apply();
}

export function isMotionReduced(): boolean {
  return document.documentElement.hasAttribute(ATTRIBUTE);
}

export function chooseMotion(choice: ReduceMotion) {
  chosen = choice;
  apply();
}
