export type ViewerAction =
  | "orbit"
  | "flight"
  | "walk"
  | "pick"
  | "drag"
  | "capture"
  | "lighting"
  | "xray"
  | "reset"
  | "layer-down"
  | "layer-up";

export interface KeyPress {
  key: string;
  ctrlKey: boolean;
  altKey: boolean;
  metaKey: boolean;
}

const ACTIONS: Record<string, ViewerAction> = {
  "1": "orbit",
  "2": "flight",
  "3": "walk",
  v: "pick",
  h: "drag",
  c: "capture",
  l: "lighting",
  x: "xray",
  r: "reset",
  "[": "layer-down",
  "]": "layer-up",
};

export function viewerAction(press: KeyPress): ViewerAction | null {
  if (press.ctrlKey || press.altKey || press.metaKey) return null;
  return ACTIONS[press.key.toLowerCase()] ?? null;
}

export function typingIn(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  return (
    target.isContentEditable ||
    target.closest("input, textarea, select, [role=slider]") !== null
  );
}
