import {
  canGoBack,
  canGoForward,
  current,
  historyOf,
  visited,
  wentBack,
  wentForward,
  type History,
} from "../history";
import { listenerSet } from "../listeners";
import {
  colourAt,
  fillAt,
  lineBetween,
  paintAt,
  type Point,
  type Region,
  type Tool,
} from "./paint";

const MOST_STEPS = 100;

export interface Brush {
  tool: Tool;
  colour: string;
  mirror: boolean;
  regions: Region[];
}

export interface Editing {
  pixels: Uint8ClampedArray;
  revisionNow: () => number;
  canUndo: () => boolean;
  canRedo: () => boolean;
  isDirty: () => boolean;
  stroke: (brush: Brush, from: Point | null, to: Point) => string | null;
  endStroke: () => void;
  undo: () => void;
  redo: () => void;
  markSaved: () => void;
  onChange: (listener: () => void) => () => void;
}

function isSame(one: Uint8ClampedArray, other: Uint8ClampedArray): boolean {
  return one.every((value, index) => value === other[index]);
}

export function createEditing(start: Uint8ClampedArray): Editing {
  const pixels = new Uint8ClampedArray(start);
  const listeners = listenerSet();
  let history: History<Uint8ClampedArray> = historyOf(
    new Uint8ClampedArray(start),
  );
  let saved = current(history);
  let revision = 0;
  let touched = false;

  const changed = () => {
    revision += 1;
    listeners.tell();
  };
  const restored = (next: History<Uint8ClampedArray>) => {
    if (next === history) return;
    history = next;
    pixels.set(current(history));
    changed();
  };

  return {
    pixels,
    revisionNow: () => revision,
    canUndo: () => canGoBack(history),
    canRedo: () => canGoForward(history),
    isDirty: () => current(history) !== saved,
    stroke(brush, from, to) {
      const { tool, colour, mirror, regions } = brush;
      if (tool === "pick") return colourAt(pixels, ...to);
      let painted = false;
      if (tool === "fill") {
        painted = fillAt(pixels, regions, to, colour, mirror);
      } else {
        const ink = tool === "eraser" ? null : colour;
        for (const point of lineBetween(from ?? to, to)) {
          painted = paintAt(pixels, regions, point, ink, mirror) || painted;
        }
      }
      if (painted) {
        touched = true;
        changed();
      }
      return null;
    },
    endStroke() {
      if (!touched) return;
      touched = false;
      const next = visited(history, new Uint8ClampedArray(pixels), isSame);
      const over = next.entries.length - MOST_STEPS;
      history =
        over > 0
          ? { entries: next.entries.slice(over), index: next.index - over }
          : next;
      changed();
    },
    undo: () => restored(wentBack(history)),
    redo: () => restored(wentForward(history)),
    markSaved() {
      saved = current(history);
      changed();
    },
    onChange: (listener) => listeners.add(listener),
  };
}
