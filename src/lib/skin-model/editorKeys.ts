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
  label: string;
  keys: string;
}

export const TOOLS: ToolRow[] = [
  { tool: "pencil", label: "Pencil", keys: "B" },
  { tool: "eraser", label: "Eraser", keys: "E" },
  { tool: "fill", label: "Fill", keys: "G" },
  { tool: "pick", label: "Pick a colour", keys: "I" },
  { tool: "replace", label: "Replace a colour everywhere", keys: "R" },
  { tool: "lighten", label: "Lighten", keys: "L" },
  { tool: "darken", label: "Darken", keys: "D" },
];

export const EDITOR_KEYS = {
  mirror: { label: "Mirror left and right", keys: "M" },
  grid: { label: "Pixel grid", keys: "H" },
  undo: { label: "Undo", keys: "Ctrl Z" },
  redo: { label: "Redo", keys: "Ctrl Y" },
  zoomIn: { label: "Zoom in", keys: "+" },
  zoomOut: { label: "Zoom out", keys: "-" },
  fit: { label: "Show all of it", keys: "0" },
  swap: { label: "Swap the sheet and the model", keys: "V" },
  apart: { label: "Take the player apart", keys: "X" },
};

export const ZOOM_STEP = 1.5;
export const RESET_LABEL = "Reset rotation";
export const PAN_HINT = "Scroll to zoom, hold Space and drag to move";
export const MODEL_HINT = "Drag beside the player to turn, scroll to zoom";
export const BESIDE_HINT = "Drag here to turn, scroll to zoom";
export const ZOOMED_HINT = "Right button turns, hold Space and drag to move";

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
  return stage === "sheet"
    ? "Paint on the model, large"
    : "Paint on the sheet, large";
}

export function restingLine(
  over: Surface | null,
  stage: Surface,
  modelFramed: boolean,
): string {
  if ((over ?? stage) === "sheet") return PAN_HINT;
  if (!modelFramed) return ZOOMED_HINT;
  return over === "model" ? BESIDE_HINT : MODEL_HINT;
}
