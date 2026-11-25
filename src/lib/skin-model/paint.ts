import type { SkinVariant } from "../generated/SkinVariant";
import { partsOf, SHEET_SIDE } from "./parts";

export type Tool = "pencil" | "eraser" | "fill" | "pick";
export type Face = "top" | "bottom" | "right" | "front" | "left" | "back";
export type Area = [x: number, y: number, width: number, height: number];
export type Point = [x: number, y: number];

export interface Region {
  area: Area;
  part: number;
  face: Face;
  outer: boolean;
}

const CHANNELS = 4;
const SOLID = 255;
const SEEN_FROM = 128;
const PART_NAMES = [
  "Head",
  "Body",
  "Right arm",
  "Left arm",
  "Right leg",
  "Left leg",
];
const PARTNERS = [0, 1, 3, 2, 5, 4];
const OPPOSITE: Record<Face, Face> = {
  top: "top",
  bottom: "bottom",
  right: "left",
  front: "front",
  left: "right",
  back: "back",
};
const BLANK_SHADES = [
  "#c8c8c8",
  "#a9a9a9",
  "#b9b9b9",
  "#b9b9b9",
  "#8e8e8e",
  "#8e8e8e",
];

export function regionsOf(variant: SkinVariant): Region[] {
  return partsOf(variant).flatMap((part, index) =>
    [false, true].flatMap((outer) => {
      const u = outer ? part.outerU : part.u;
      const v = outer ? part.outerV : part.v;
      const { w, h, d } = part;
      const faces: [Face, Area][] = [
        ["top", [u + d, v, w, d]],
        ["bottom", [u + d + w, v, w, d]],
        ["right", [u, v + d, d, h]],
        ["front", [u + d, v + d, w, h]],
        ["left", [u + d + w, v + d, d, h]],
        ["back", [u + 2 * d + w, v + d, w, h]],
      ];
      return faces.map(([face, area]) => ({ area, part: index, face, outer }));
    }),
  );
}

export function regionAt(
  regions: Region[],
  x: number,
  y: number,
): Region | null {
  return (
    regions.find(
      ({ area: [left, top, width, height] }) =>
        x >= left && x < left + width && y >= top && y < top + height,
    ) ?? null
  );
}

export function regionLabel(region: Region): string {
  const layer = region.outer ? ", outer layer" : "";
  return `${PART_NAMES[region.part]}, ${region.face}${layer}`;
}

export function mirroredAt(
  regions: Region[],
  x: number,
  y: number,
): Point | null {
  const from = regionAt(regions, x, y);
  if (!from) return null;
  const to = regions.find(
    (region) =>
      region.part === PARTNERS[from.part] &&
      region.outer === from.outer &&
      region.face === OPPOSITE[from.face],
  );
  if (!to) return null;
  const [fromX, fromY, width] = from.area;
  return [to.area[0] + (width - 1 - (x - fromX)), to.area[1] + (y - fromY)];
}

export function hexOf(red: number, green: number, blue: number): string {
  return `#${[red, green, blue].map((part) => part.toString(16).padStart(2, "0")).join("")}`;
}

export function rgbOf(hex: string): [number, number, number] {
  const value = Number.parseInt(hex.slice(1), 16);
  return [value >> 16, (value >> 8) & 255, value & 255];
}

export function colourAt(
  pixels: Uint8ClampedArray,
  x: number,
  y: number,
): string | null {
  const at = (y * SHEET_SIDE + x) * CHANNELS;
  if (pixels[at + 3] < SEEN_FROM) return null;
  return hexOf(pixels[at], pixels[at + 1], pixels[at + 2]);
}

function put(
  pixels: Uint8ClampedArray,
  x: number,
  y: number,
  colour: string | null,
): boolean {
  const at = (y * SHEET_SIDE + x) * CHANNELS;
  const [red, green, blue, alpha] = colour
    ? [...rgbOf(colour), SOLID]
    : [0, 0, 0, 0];
  if (
    pixels[at] === red &&
    pixels[at + 1] === green &&
    pixels[at + 2] === blue &&
    pixels[at + 3] === alpha
  ) {
    return false;
  }
  pixels.set([red, green, blue, alpha], at);
  return true;
}

function targetsOf(
  regions: Region[],
  x: number,
  y: number,
  mirror: boolean,
): { point: Point; region: Region }[] {
  const points: Point[] = [[x, y]];
  const twin = mirror ? mirroredAt(regions, x, y) : null;
  if (twin && (twin[0] !== x || twin[1] !== y)) points.push(twin);
  return points.flatMap((point) => {
    const region = regionAt(regions, ...point);
    return region ? [{ point, region }] : [];
  });
}

export function paintAt(
  pixels: Uint8ClampedArray,
  regions: Region[],
  [x, y]: Point,
  colour: string | null,
  mirror: boolean,
): boolean {
  let changed = false;
  for (const { point, region } of targetsOf(regions, x, y, mirror)) {
    if (colour === null && !region.outer) continue;
    changed = put(pixels, ...point, colour) || changed;
  }
  return changed;
}

export function fillAt(
  pixels: Uint8ClampedArray,
  regions: Region[],
  [x, y]: Point,
  colour: string,
  mirror: boolean,
): boolean {
  let changed = false;
  for (const { point, region } of targetsOf(regions, x, y, mirror)) {
    const [left, top, width, height] = region.area;
    const wanted = colourAt(pixels, ...point);
    if (wanted === colour) continue;
    const waiting: Point[] = [point];
    while (waiting.length > 0) {
      const [nextX, nextY] = waiting.pop() as Point;
      const inside =
        nextX >= left &&
        nextX < left + width &&
        nextY >= top &&
        nextY < top + height;
      if (!inside || colourAt(pixels, nextX, nextY) !== wanted) continue;
      put(pixels, nextX, nextY, colour);
      changed = true;
      waiting.push(
        [nextX + 1, nextY],
        [nextX - 1, nextY],
        [nextX, nextY + 1],
        [nextX, nextY - 1],
      );
    }
  }
  return changed;
}

export function lineBetween([fromX, fromY]: Point, [toX, toY]: Point): Point[] {
  const points: Point[] = [];
  const stepX = Math.sign(toX - fromX);
  const stepY = Math.sign(toY - fromY);
  const spanX = Math.abs(toX - fromX);
  const spanY = Math.abs(toY - fromY);
  let x = fromX;
  let y = fromY;
  let error = spanX - spanY;
  for (;;) {
    points.push([x, y]);
    if (x === toX && y === toY) return points;
    const doubled = error * 2;
    if (doubled > -spanY) {
      error -= spanY;
      x += stepX;
    }
    if (doubled < spanX) {
      error += spanX;
      y += stepY;
    }
  }
}

export function coloursOf(pixels: Uint8ClampedArray, limit: number): string[] {
  const counts = new Map<string, number>();
  for (let y = 0; y < SHEET_SIDE; y++) {
    for (let x = 0; x < SHEET_SIDE; x++) {
      const colour = colourAt(pixels, x, y);
      if (colour) counts.set(colour, (counts.get(colour) ?? 0) + 1);
    }
  }
  return [...counts]
    .sort((one, other) => other[1] - one[1])
    .slice(0, limit)
    .map(([colour]) => colour);
}

export function blankSheet(variant: SkinVariant): Uint8ClampedArray {
  const pixels = new Uint8ClampedArray(SHEET_SIDE * SHEET_SIDE * CHANNELS);
  for (const { area, part, outer } of regionsOf(variant)) {
    if (outer) continue;
    const [left, top, width, height] = area;
    for (let y = top; y < top + height; y++) {
      for (let x = left; x < left + width; x++) {
        put(pixels, x, y, BLANK_SHADES[part]);
      }
    }
  }
  return pixels;
}
