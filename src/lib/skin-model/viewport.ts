import { numberLabel } from "../format";
import type { Point } from "./paint";
import { SHEET_SIDE } from "./parts";

export interface View {
  scale: number;
  x: number;
  y: number;
}

export interface Size {
  width: number;
  height: number;
}

export const MOST_SCALE = 48;
export const GRID_FROM_SCALE = 6;
const MARGIN = 16;
const SHARE: Intl.NumberFormatOptions = {
  style: "percent",
  maximumFractionDigits: 0,
  useGrouping: false,
};

function fitScaleOf({ width, height }: Size): number {
  return Math.max(1, (Math.min(width, height) - 2 * MARGIN) / SHEET_SIDE);
}

function held(view: View, size: Size): View {
  const span = SHEET_SIDE * view.scale;
  const along = (offset: number, room: number) =>
    span <= room
      ? (room - span) / 2
      : Math.min(MARGIN, Math.max(room - span - MARGIN, offset));
  return {
    scale: view.scale,
    x: along(view.x, size.width),
    y: along(view.y, size.height),
  };
}

export function fittedTo(size: Size): View {
  return held({ scale: fitScaleOf(size), x: 0, y: 0 }, size);
}

export function isFitted(view: View, size: Size): boolean {
  return Math.abs(view.scale - fitScaleOf(size)) < 0.001;
}

export function zoomedAt(
  view: View,
  size: Size,
  factor: number,
  [atX, atY]: Point,
): View {
  const scale = Math.min(
    MOST_SCALE,
    Math.max(fitScaleOf(size), view.scale * factor),
  );
  const kept = scale / view.scale;
  return held(
    {
      scale,
      x: atX - (atX - view.x) * kept,
      y: atY - (atY - view.y) * kept,
    },
    size,
  );
}

export function pannedBy(
  view: View,
  size: Size,
  byX: number,
  byY: number,
): View {
  return held({ scale: view.scale, x: view.x + byX, y: view.y + byY }, size);
}

export function pixelAt(view: View, [atX, atY]: Point): Point | null {
  const x = Math.floor((atX - view.x) / view.scale);
  const y = Math.floor((atY - view.y) / view.scale);
  const inside = x >= 0 && y >= 0 && x < SHEET_SIDE && y < SHEET_SIDE;
  return inside ? [x, y] : null;
}

export function zoomLabel(view: View, size: Size): string {
  return numberLabel(view.scale / fitScaleOf(size), SHARE);
}
