import { listenerSet } from "./listeners";

let system = false;
const listeners = listenerSet();

function apply(next: boolean) {
  document.documentElement.dataset.systemFrame = String(next);
  if (next === system) return;
  system = next;
  listeners.tell();
}

export function onFrameChange(listener: () => void): () => void {
  return listeners.add(listener);
}

export function usesSystemFrameNow(): boolean {
  return system;
}

export function followWindowFrame() {
  apply(document.documentElement.dataset.systemFrame === "true");
}

export function chooseFrame(systemFrame: boolean) {
  apply(systemFrame);
}
