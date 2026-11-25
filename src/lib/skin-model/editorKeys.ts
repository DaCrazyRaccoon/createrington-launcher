import type { Tool } from "./paint";

export type EditorAction =
  | { act: "tool"; tool: Tool }
  | { act: "mirror" }
  | { act: "grid" }
  | { act: "undo" }
  | { act: "redo" }
  | { act: "zoom-in" }
  | { act: "zoom-out" }
  | { act: "fit" };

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
];

export const EDITOR_KEYS = {
  mirror: { label: "Mirror left and right", keys: "M" },
  grid: { label: "Pixel grid", keys: "H" },
  undo: { label: "Undo", keys: "Ctrl Z" },
  redo: { label: "Redo", keys: "Ctrl Y" },
  zoomIn: { label: "Zoom in", keys: "+" },
  zoomOut: { label: "Zoom out", keys: "-" },
  fit: { label: "Show the whole skin", keys: "0" },
};

export const PAN_HINT = "Scroll to zoom, hold Space and drag to move";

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
  if (key === "m") return { act: "mirror" };
  if (key === "h") return { act: "grid" };
  if (key === "+" || key === "=") return { act: "zoom-in" };
  if (key === "-") return { act: "zoom-out" };
  if (key === "0") return { act: "fit" };
  return null;
}
