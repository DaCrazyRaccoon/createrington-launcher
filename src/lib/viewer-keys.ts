import { i18n, type MessageDescriptor } from "@lingui/core";
import { msg } from "@lingui/core/macro";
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
  label: MessageDescriptor;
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
  play: { key: " ", shown: "Space", label: msg`Play or pause` },
  "layer-down": { key: "[", shown: "[", label: msg`Layer down` },
  "layer-up": { key: "]", shown: "]", label: msg`Layer up` },
  orbit: {
    key: "1",
    shown: "1",
    label: msg({
      message: "Orbit",
      comment: "Camera mode of the schematic viewer",
    }),
  },
  flight: {
    key: "2",
    shown: "2",
    label: msg({
      message: "Fly",
      comment: "Camera mode of the schematic viewer",
    }),
  },
  walk: {
    key: "3",
    shown: "3",
    label: msg({
      message: "Walk",
      comment: "Camera mode of the schematic viewer",
    }),
  },
  drag: {
    key: "h",
    shown: "H",
    label: msg({
      message: "Drag",
      comment: "What a click does in the schematic viewer: moves the view",
    }),
  },
  pick: {
    key: "v",
    shown: "V",
    label: msg({
      message: "Select",
      comment: "What a click does in the schematic viewer: picks a block",
    }),
  },
  lighting: { key: "l", shown: "L", label: msg`Lighting` },
  capture: {
    key: "c",
    shown: "C",
    label: msg({
      message: "Capture",
      comment: "Button: takes a picture of the schematic",
    }),
  },
  reset: { key: "r", shown: "R", label: msg`Reset` },
};

const HELP: { what: MessageDescriptor; actions: ViewerAction[] }[] = [
  { what: VIEWER_KEYS.play.label, actions: ["play"] },
  { what: msg`Layer down or up`, actions: ["layer-down", "layer-up"] },
  { what: msg`Orbit, Fly, Walk`, actions: ["orbit", "flight", "walk"] },
  { what: msg`Drag, Select`, actions: ["drag", "pick"] },
  { what: VIEWER_KEYS.lighting.label, actions: ["lighting"] },
  { what: VIEWER_KEYS.capture.label, actions: ["capture"] },
  { what: VIEWER_KEYS.reset.label, actions: ["reset"] },
];

export function viewerKeyRows(): KeyRow[] {
  return HELP.map(({ what, actions }) => ({
    what: i18n._(what),
    keys: actions.map((action) => VIEWER_KEYS[action].shown).join(" "),
  }));
}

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
