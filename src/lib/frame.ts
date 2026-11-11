let system = false;
const listeners = new Set<() => void>();

function apply(next: boolean) {
  document.documentElement.dataset.systemFrame = String(next);
  if (next === system) return;
  system = next;
  listeners.forEach((listener) => listener());
}

export function onFrameChange(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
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
