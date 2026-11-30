import { MOVEMENT_KEYS } from "./schematic/movement";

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

export interface KeyEvent extends KeyPress {
  type: string;
  code: string;
  target: EventTarget | null;
  defaultPrevented: boolean;
}

export interface ViewerKey {
  key: string;
  shown: string;
  label: string;
}

export interface KeyRow {
  what: string;
  keys: string;
}

export interface CanvasKeys {
  holdsPointer: () => boolean;
  letGoJustNow: () => boolean;
  move: (code: string, down: boolean) => void;
  act: (action: ViewerAction) => void;
}

export interface KeyScene {
  locked: boolean;
  letGoJustNow: boolean;
  layered: boolean;
  acts: boolean;
  previous: boolean;
  next: boolean;
}

export type KeyRoute =
  | { to: "nothing" }
  | { to: "let-go" }
  | { to: "move" }
  | { to: "action"; action: ViewerAction }
  | { to: "close" }
  | { to: "previous" }
  | { to: "next" }
  | { to: "tab" };

export const VIEWER_KEYS: Record<ViewerAction, ViewerKey> = {
  play: { key: " ", shown: "Space", label: "Play or pause" },
  "layer-down": { key: "[", shown: "[", label: "Layer down" },
  "layer-up": { key: "]", shown: "]", label: "Layer up" },
  orbit: { key: "1", shown: "1", label: "Orbit" },
  flight: { key: "2", shown: "2", label: "Fly" },
  walk: { key: "3", shown: "3", label: "Walk" },
  drag: { key: "h", shown: "H", label: "Drag" },
  pick: { key: "v", shown: "V", label: "Select" },
  lighting: { key: "l", shown: "L", label: "Lighting" },
  capture: { key: "c", shown: "C", label: "Capture" },
  reset: { key: "r", shown: "R", label: "Reset" },
};

const HELP: { what?: string; actions: ViewerAction[] }[] = [
  { actions: ["play"] },
  { what: "Layer down or up", actions: ["layer-down", "layer-up"] },
  { actions: ["orbit", "flight", "walk"] },
  { actions: ["drag", "pick"] },
  { actions: ["lighting"] },
  { actions: ["capture"] },
  { actions: ["reset"] },
];

export const VIEWER_KEY_ROWS: KeyRow[] = HELP.map(({ what, actions }) => ({
  what: what ?? actions.map((action) => VIEWER_KEYS[action].label).join(", "),
  keys: actions.map((action) => VIEWER_KEYS[action].shown).join(" "),
}));

const ACTIONS = new Map(
  (Object.keys(VIEWER_KEYS) as ViewerAction[]).map((action) => [
    VIEWER_KEYS[action].key,
    action,
  ]),
);

const NOTHING: KeyRoute = { to: "nothing" };

export function viewerAction(press: KeyPress): ViewerAction | null {
  if (press.ctrlKey || press.altKey || press.metaKey) return null;
  return ACTIONS.get(press.key.toLowerCase()) ?? null;
}

export function isTypingIn(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  return (
    target.isContentEditable ||
    target.closest("input, textarea, select, [role=slider]") !== null
  );
}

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

function isOnSlider(target: EventTarget | null): boolean {
  return (
    target instanceof HTMLElement && target.closest("[role=slider]") !== null
  );
}

export function keyRoute(event: KeyEvent, scene: KeyScene): KeyRoute {
  const down = event.type === "keydown";
  if (down && event.code === "Escape") {
    if (scene.locked) return { to: "let-go" };
    if (scene.letGoJustNow) return NOTHING;
  }
  if (scene.locked) {
    return MOVEMENT_KEYS.has(event.code) ? { to: "move" } : NOTHING;
  }
  if (!down || scene.layered) return NOTHING;
  if (scene.acts && !isTypingIn(event.target)) {
    const action = viewerAction(event);
    if (action && !pressesControl(action, event.target)) {
      return { to: "action", action };
    }
  }
  if (event.defaultPrevented) return NOTHING;
  if (event.key === "Escape") return { to: "close" };
  if (isOnSlider(event.target)) return NOTHING;
  if (event.key === "ArrowLeft" && scene.previous) return { to: "previous" };
  if (event.key === "ArrowRight" && scene.next) return { to: "next" };
  if (event.key === "Tab") return { to: "tab" };
  return NOTHING;
}
