import { useMemo, useState, useSyncExternalStore } from "react";
import { createEditing, type Editing } from "@/lib/skin-model/editing";
import {
  coloursOf,
  regionsOf,
  type Point,
  type Region,
  type Tool,
} from "@/lib/skin-model/paint";
import { SHEET_SIDE } from "@/lib/skin-model/parts";
import type { SkinVariant } from "@/lib/skins";

const START_COLOUR = "#3a7bd5";
const MOST_SWATCHES = 16;

interface Work {
  editing: Editing;
  sheet: HTMLCanvasElement;
}

export interface SkinEditorState {
  sheet: HTMLCanvasElement;
  pixels: Uint8ClampedArray;
  revision: number;
  regions: Region[];
  tool: Tool;
  colour: string;
  mirror: boolean;
  grid: boolean;
  outer: boolean;
  variant: SkinVariant;
  swatches: string[];
  canUndo: boolean;
  canRedo: boolean;
  dirty: boolean;
  setTool: (tool: Tool) => void;
  setColour: (colour: string) => void;
  setVariant: (variant: SkinVariant) => void;
  toggleMirror: () => void;
  toggleGrid: () => void;
  toggleOuter: () => void;
  stroke: (from: Point | null, to: Point) => void;
  endStroke: () => void;
  undo: () => void;
  redo: () => void;
  image: () => string;
  markSaved: () => void;
}

function workOn(start: Uint8ClampedArray): Work {
  const editing = createEditing(start);
  const sheet = document.createElement("canvas");
  sheet.width = SHEET_SIDE;
  sheet.height = SHEET_SIDE;
  const context = sheet.getContext("2d");
  const shown = () => {
    if (!context) return;
    const image = context.createImageData(SHEET_SIDE, SHEET_SIDE);
    image.data.set(editing.pixels);
    context.putImageData(image, 0, 0);
  };
  shown();
  editing.onChange(shown);
  return { editing, sheet };
}

export function useSkinEditor(
  start: Uint8ClampedArray,
  startVariant: SkinVariant,
): SkinEditorState {
  const [{ editing, sheet }] = useState(() => workOn(start));
  const revision = useSyncExternalStore(editing.onChange, editing.revisionNow);
  const [tool, setTool] = useState<Tool>("pencil");
  const [colour, setColour] = useState(START_COLOUR);
  const [variant, setVariant] = useState(startVariant);
  const [savedVariant, setSavedVariant] = useState(startVariant);
  const [mirror, setMirror] = useState(false);
  const [grid, setGrid] = useState(true);
  const [outer, setOuter] = useState(true);
  const regions = useMemo(() => regionsOf(variant), [variant]);
  const [swatches] = useState(() => coloursOf(editing.pixels, MOST_SWATCHES));

  return {
    sheet,
    pixels: editing.pixels,
    revision,
    regions,
    tool,
    colour,
    mirror,
    grid,
    outer,
    variant,
    swatches,
    canUndo: editing.canUndo(),
    canRedo: editing.canRedo(),
    dirty: editing.isDirty() || variant !== savedVariant,
    setTool,
    setColour,
    setVariant,
    toggleMirror: () => setMirror((on) => !on),
    toggleGrid: () => setGrid((on) => !on),
    toggleOuter: () => setOuter((on) => !on),
    stroke(from, to) {
      const picked = editing.stroke(
        { tool, colour, mirror, regions },
        from,
        to,
      );
      if (tool === "pick" && picked) {
        setColour(picked);
        setTool("pencil");
      }
    },
    endStroke: editing.endStroke,
    undo: editing.undo,
    redo: editing.redo,
    image: () => sheet.toDataURL("image/png"),
    markSaved() {
      setSavedVariant(variant);
      editing.markSaved();
    },
  };
}
