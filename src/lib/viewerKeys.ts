export type ViewerAction =
  | "orbit"
  | "flight"
  | "walk"
  | "pick"
  | "drag"
  | "capture"
  | "lighting"
  | "reset"
  | "layer-down"
  | "layer-up"
  | "play";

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
  r: "reset",
  "[": "layer-down",
  "]": "layer-up",
  " ": "play",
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

/** Whether Space would press the focused control, which then must not also play or pause. */
export function pressesControl(
  action: ViewerAction,
  target: EventTarget | null,
): boolean {
  return (
    action === "play" &&
    target instanceof HTMLElement &&
    target.closest(
      "button, a, [role=menuitem], [role=menuitemradio], [role=menuitemcheckbox], [role=tab]",
    ) !== null
  );
}
