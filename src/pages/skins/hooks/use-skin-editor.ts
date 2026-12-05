import {
  useCallback,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import { createEditing, type Editing } from "@/lib/skin-model/editing";
import { restingLine, type Surface } from "@/lib/skin-model/editor-keys";
import { createFigure, type Figure } from "@/lib/skin-model/figure";
import {
  colourAt,
  coloursOf,
  marksAt,
  paintsAlongADrag,
  previewOf,
  regionsOf,
  usedLast,
  type Focus,
  type Point,
  type Region,
  type Tool,
} from "@/lib/skin-model/paint";
import { hoverLine } from "@/lib/skin-model/paint-labels";
import { EVERY_PART, SHEET_SIDE, type Layer } from "@/lib/skin-model/parts";
import { shareLabel } from "@/lib/skin-model/viewport";
import type { SkinVariant } from "@/lib/skins";

const START_COLOUR = "#3a7bd5";
const MOST_SWATCHES = 48;
const MOST_RECENT = 8;
const RECENT_KEY = "skin-editor:recent-colours";
const COUNTED_TOOLS: Tool[] = ["pencil", "fill", "replace"];

export interface Zoom {
  label: string;
  framed: boolean;
}

export interface SurfaceView {
  zoomBy: (factor: number) => void;
  frame: () => void;
}

interface Work {
  editing: Editing;
  sheet: HTMLCanvasElement;
  figure: Figure;
}

export interface SkinEditorState {
  sheet: HTMLCanvasElement;
  figure: Figure;
  pixels: Uint8ClampedArray;
  revision: number;
  regions: Region[];
  tool: Tool;
  colour: string;
  mirror: boolean;
  grid: boolean;
  layer: Layer;
  shown: ReadonlySet<number>;
  focus: Focus;
  apart: boolean;
  posed: boolean;
  variant: SkinVariant;
  swatches: string[];
  recent: string[];
  stage: Surface;
  over: Surface | null;
  hover: Point | null;
  marks: Point[];
  changing: Point[];
  line: string;
  zooms: Record<Surface, Zoom>;
  canUndo: boolean;
  canRedo: boolean;
  dirty: boolean;
  setTool: (tool: Tool) => void;
  setColour: (colour: string) => void;
  setVariant: (variant: SkinVariant) => void;
  setLayer: (layer: Layer) => void;
  setHover: (point: Point | null) => void;
  setOver: (surface: Surface | null) => void;
  setPosed: (posed: boolean) => void;
  toggleMirror: () => void;
  toggleGrid: () => void;
  toggleApart: () => void;
  showPart: (part: number, more: boolean) => void;
  showAll: () => void;
  swap: () => void;
  register: (surface: Surface, view: SurfaceView | null) => void;
  zoomed: (surface: Surface, zoom: Zoom) => void;
  zoomBy: (factor: number) => void;
  frameAll: () => void;
  press: (point: Point, alt: boolean) => void;
  drag: (from: Point | null, to: Point) => void;
  release: () => void;
  take: (pixels: Uint8ClampedArray) => void;
  undo: () => void;
  redo: () => void;
  image: () => string;
  markSaved: () => void;
}

function framedZoom(): Zoom {
  return { label: shareLabel(1), framed: true };
}

function recentNow(): string[] {
  try {
    const kept: unknown = JSON.parse(localStorage.getItem(RECENT_KEY) ?? "[]");
    if (!Array.isArray(kept)) return [];
    return kept
      .filter((one): one is string => typeof one === "string")
      .slice(0, MOST_RECENT);
  } catch {
    return [];
  }
}

function keepRecent(recent: string[]) {
  try {
    localStorage.setItem(RECENT_KEY, JSON.stringify(recent));
  } catch {
    return;
  }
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
  return { editing, sheet, figure: createFigure() };
}

export function useSkinEditor(
  start: Uint8ClampedArray,
  startVariant: SkinVariant,
): SkinEditorState {
  const [{ editing, sheet, figure }] = useState(() => workOn(start));
  const revision = useSyncExternalStore(editing.onChange, editing.revisionNow);
  const [tool, setTool] = useState<Tool>("pencil");
  const [colour, setColour] = useState(START_COLOUR);
  const [variant, setVariant] = useState(startVariant);
  const [savedVariant, setSavedVariant] = useState(startVariant);
  const [mirror, setMirror] = useState(false);
  const [grid, setGrid] = useState(true);
  const [layer, setLayer] = useState<Layer>("both");
  const [shown, setShown] = useState<ReadonlySet<number>>(EVERY_PART);
  const [apart, setApart] = useState(false);
  const [posed, setPosed] = useState(false);
  const [stage, setStage] = useState<Surface>("sheet");
  const [over, setOver] = useState<Surface | null>(null);
  const [hover, setHover] = useState<Point | null>(null);
  const [recent, setRecent] = useState(recentNow);
  const [zooms, setZooms] = useState<Record<Surface, Zoom>>(() => ({
    sheet: framedZoom(),
    model: framedZoom(),
  }));
  const views = useRef<Record<Surface, SurfaceView | null>>({
    sheet: null,
    model: null,
  });
  const stroking = useRef(false);
  const { pixels } = editing;

  const regions = useMemo(() => regionsOf(variant), [variant]);
  const focus = useMemo<Focus>(() => ({ shown, layer }), [shown, layer]);
  const painted = useMemo(() => ({ pixels, revision }), [pixels, revision]);
  const swatches = useMemo(
    () => coloursOf(painted.pixels, MOST_SWATCHES),
    [painted],
  );
  const changing = useMemo(
    () =>
      hover
        ? previewOf(painted.pixels, regions, tool, hover, mirror, focus)
        : [],
    [painted, regions, tool, hover, mirror, focus],
  );
  const marks = useMemo(
    () =>
      hover && tool !== "replace" ? marksAt(regions, hover, mirror, focus) : [],
    [regions, tool, hover, mirror, focus],
  );
  const brush = { tool, colour, mirror, regions, focus };
  const register = useCallback((surface: Surface, view: SurfaceView | null) => {
    views.current[surface] = view;
  }, []);
  const zoomed = useCallback((surface: Surface, zoom: Zoom) => {
    setZooms((now) =>
      now[surface].label === zoom.label && now[surface].framed === zoom.framed
        ? now
        : { ...now, [surface]: zoom },
    );
  }, []);

  function frameAll() {
    views.current.sheet?.frame();
    views.current.model?.frame();
  }

  return {
    sheet,
    figure,
    pixels,
    revision,
    regions,
    tool,
    colour,
    mirror,
    grid,
    layer,
    shown,
    focus,
    apart,
    posed,
    variant,
    swatches,
    recent,
    stage,
    over,
    hover,
    marks,
    changing,
    line:
      (hover &&
        hoverLine(pixels, regions, tool, hover, changing.length, focus)) ??
      restingLine(over, stage, zooms.model.framed),
    zooms,
    canUndo: editing.canUndo(),
    canRedo: editing.canRedo(),
    dirty: editing.isDirty() || variant !== savedVariant,
    setTool,
    setColour,
    setVariant,
    setLayer,
    setOver,
    setPosed,
    setHover(point) {
      setHover((now) =>
        now?.[0] === point?.[0] && now?.[1] === point?.[1] ? now : point,
      );
    },
    toggleMirror: () => setMirror((on) => !on),
    toggleGrid: () => setGrid((on) => !on),
    toggleApart() {
      setApart((on) => !on);
      views.current.model?.frame();
    },
    showPart(part, more) {
      setShown((now) => {
        if (!more) {
          return now.size === 1 && now.has(part) ? EVERY_PART : new Set([part]);
        }
        const next = new Set(now);
        if (!next.delete(part)) next.add(part);
        return next.size === 0 ? now : next;
      });
      views.current.model?.frame();
    },
    showAll() {
      setShown(EVERY_PART);
      views.current.model?.frame();
    },
    swap() {
      setStage((now) => (now === "sheet" ? "model" : "sheet"));
      setHover(null);
      setOver(null);
    },
    register,
    zoomed,
    zoomBy(factor) {
      views.current[over ?? stage]?.zoomBy(factor);
    },
    frameAll,
    press(point, alt) {
      if (alt || tool === "pick") {
        const picked = colourAt(pixels, ...point);
        if (picked) setColour(picked);
        if (picked && tool === "pick") setTool("pencil");
        return;
      }
      stroking.current = true;
      editing.stroke(brush, null, point);
    },
    drag(from, to) {
      if (!stroking.current || !paintsAlongADrag(tool)) return;
      editing.stroke(brush, from, to);
    },
    release() {
      if (!stroking.current) return;
      stroking.current = false;
      if (!editing.endStroke() || !COUNTED_TOOLS.includes(tool)) return;
      const next = usedLast(recent, colour, MOST_RECENT);
      setRecent(next);
      keepRecent(next);
    },
    take: editing.take,
    undo: editing.undo,
    redo: editing.redo,
    image: () => sheet.toDataURL("image/png"),
    markSaved() {
      setSavedVariant(variant);
      editing.markSaved();
    },
  };
}
