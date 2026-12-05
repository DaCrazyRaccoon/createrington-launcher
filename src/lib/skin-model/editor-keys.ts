import { i18n, type MessageDescriptor } from "@lingui/core";
import { msg, t } from "@lingui/core/macro";
import type { Tool } from "./paint";

export type Surface = "sheet" | "model";

export type EditorAction =
  | { act: "tool"; tool: Tool }
  | { act: "mirror" }
  | { act: "grid" }
  | { act: "undo" }
  | { act: "redo" }
  | { act: "zoom-in" }
  | { act: "zoom-out" }
  | { act: "fit" }
  | { act: "swap" }
  | { act: "apart" };

export interface EditorPress {
  key: string;
  ctrlKey: boolean;
  metaKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
}

export interface ToolRow {
  tool: Tool;
  label: MessageDescriptor;
  keys: string;
}

export const TOOLS: ToolRow[] = [
  { tool: "pencil", label: msg`Pencil`, keys: "B" },
  { tool: "eraser", label: msg`Eraser`, keys: "E" },
  {
    tool: "fill",
    label: msg({ message: "Fill", comment: "Skin editor tool: fills an area" }),
    keys: "G",
  },
  { tool: "pick", label: msg`Color picker`, keys: "I" },
  { tool: "replace", label: msg`Replace color`, keys: "R" },
  { tool: "lighten", label: msg`Lighten`, keys: "L" },
  { tool: "darken", label: msg`Darken`, keys: "D" },
];

export const EDITOR_KEYS = {
  mirror: {
    label: msg({
      message: "Mirror",
      comment: "Skin editor toggle: paints the other side of the player too",
    }),
    keys: "M",
  },
  grid: { label: msg`Pixel grid`, keys: "H" },
  undo: { label: msg`Undo`, keys: "Ctrl Z" },
  redo: { label: msg`Redo`, keys: "Ctrl Y" },
  zoomIn: { label: msg`Zoom in`, keys: "+" },
  zoomOut: { label: msg`Zoom out`, keys: "-" },
  fit: { label: msg`Fit to view`, keys: "0" },
  swap: { label: msg`Swap views`, keys: "V" },
  apart: { label: msg`Separate parts`, keys: "X" },
};

export const ZOOM_STEP = 1.5;
export const RESET_LABEL = msg`Reset rotation`;
export const PAN_HINT = msg`Scroll to zoom, hold Space and drag to move`;
export const MODEL_HINT = msg`Drag beside the player to rotate, scroll to zoom`;
export const BESIDE_HINT = msg`Drag here to rotate, scroll to zoom`;
export const ZOOMED_HINT = msg`Right drag to rotate, hold Space and drag to move`;

const SIMPLE: Record<string, EditorAction> = {
  m: { act: "mirror" },
  h: { act: "grid" },
  v: { act: "swap" },
  x: { act: "apart" },
  "+": { act: "zoom-in" },
  "=": { act: "zoom-in" },
  "-": { act: "zoom-out" },
  "0": { act: "fit" },
};

export function editorActionOf(press: EditorPress): EditorAction | null {
  const key = press.key.toLowerCase();
  if (press.altKey) return null;
  if (press.ctrlKey || press.metaKey) {
    if (key === "z") return { act: press.shiftKey ? "redo" : "undo" };
    if (key === "y") return { act: "redo" };
    return null;
  }
  const row = TOOLS.find((tool) => tool.keys.toLowerCase() === key);
  if (row) return { act: "tool", tool: row.tool };
  return SIMPLE[key] ?? null;
}

export function swapLabel(stage: Surface): string {
  return stage === "sheet" ? t`Enlarge model` : t`Enlarge sheet`;
}

export function restingLine(
  over: Surface | null,
  stage: Surface,
  modelFramed: boolean,
): string {
  if ((over ?? stage) === "sheet") return i18n._(PAN_HINT);
  if (!modelFramed) return i18n._(ZOOMED_HINT);
  return i18n._(over === "model" ? BESIDE_HINT : MODEL_HINT);
}
