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
  replaceAt,
  SHADE_STEP,
  shadeAt,
  WHOLE_SKIN,
  type Focus,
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
  focus?: Focus;
}

export interface Editing {
  pixels: Uint8ClampedArray;
  revisionNow: () => number;
  canUndo: () => boolean;
  canRedo: () => boolean;
  isDirty: () => boolean;
  stroke: (brush: Brush, from: Point | null, to: Point) => string | null;
  endStroke: () => boolean;
  take: (next: Uint8ClampedArray) => void;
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
  const shaded = new Set<number>();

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

  const recorded = () => {
    shaded.clear();
    if (!touched) return false;
    touched = false;
    const next = visited(history, new Uint8ClampedArray(pixels), isSame);
    const over = next.entries.length - MOST_STEPS;
    history =
      over > 0
        ? { entries: next.entries.slice(over), index: next.index - over }
        : next;
    changed();
    return true;
  };

  return {
    pixels,
    revisionNow: () => revision,
    canUndo: () => canGoBack(history),
    canRedo: () => canGoForward(history),
    isDirty: () => current(history) !== saved,
    stroke(brush, from, to) {
      const { tool, colour, mirror, regions, focus = WHOLE_SKIN } = brush;
      if (tool === "pick") return colourAt(pixels, ...to);
      let painted = false;
      if (tool === "fill") {
        painted = fillAt(pixels, regions, to, colour, mirror, focus);
      } else if (tool === "replace") {
        painted = replaceAt(pixels, regions, to, colour, focus);
      } else {
        const by = tool === "lighten" ? SHADE_STEP : -SHADE_STEP;
        const ink = tool === "eraser" ? null : colour;
        for (const point of lineBetween(from ?? to, to)) {
          const changed =
            tool === "lighten" || tool === "darken"
              ? shadeAt(pixels, regions, point, by, mirror, shaded, focus)
              : paintAt(pixels, regions, point, ink, mirror, focus);
          painted = changed || painted;
        }
      }
      if (painted) {
        touched = true;
        changed();
      }
      return null;
    },
    endStroke: recorded,
    take(next) {
      pixels.set(next);
      touched = true;
      recorded();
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
