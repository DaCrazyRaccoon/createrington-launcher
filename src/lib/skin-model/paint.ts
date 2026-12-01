import { i18n, type MessageDescriptor } from "@lingui/core";
import { msg, plural, t } from "@lingui/core/macro";
import type { SkinVariant } from "../generated/SkinVariant";
import {
  EVERY_PART,
  PART_COUNT,
  partsOf,
  SHEET_SIDE,
  type Layer,
} from "./parts";

export type Tool =
  "pencil" | "eraser" | "fill" | "pick" | "replace" | "lighten" | "darken";
export type Face = "top" | "bottom" | "right" | "front" | "left" | "back";
export type Area = [x: number, y: number, width: number, height: number];
export type Point = [x: number, y: number];
export type Rgb = [red: number, green: number, blue: number];

export interface Region {
  area: Area;
  part: number;
  face: Face;
  outer: boolean;
}

export interface Focus {
  shown: ReadonlySet<number>;
  layer: Layer;
}

export const WHOLE_SKIN: Focus = { shown: EVERY_PART, layer: "both" };
export const SHADE_STEP = 0.05;
export const ERASER_HINT = msg`Only the outer layer can be erased`;
export const PART_NAMES: MessageDescriptor[] = [
  msg`Head`,
  msg`Body`,
  msg`Right arm`,
  msg`Left arm`,
  msg`Right leg`,
  msg`Left leg`,
];

const LAYERS: { value: Layer; label: MessageDescriptor }[] = [
  {
    value: "both",
    label: msg({
      message: "Both",
      comment: "Skin layers: the base and the outer one",
    }),
  },
  {
    value: "base",
    label: msg({
      message: "Base",
      comment: "Skin layer: the one under the outer layer",
    }),
  },
  {
    value: "outer",
    label: msg({
      message: "Outer",
      comment: "Skin layer: the one over the base layer",
    }),
  },
];
const FACE_NAMES: Record<Face, MessageDescriptor> = {
  top: msg({
    message: "top",
    comment: "Face of a body part in the skin editor",
  }),
  bottom: msg({
    message: "bottom",
    comment: "Face of a body part in the skin editor",
  }),
  right: msg({
    message: "right",
    comment: "Face of a body part in the skin editor",
  }),
  front: msg({
    message: "front",
    comment: "Face of a body part in the skin editor",
  }),
  left: msg({
    message: "left",
    comment: "Face of a body part in the skin editor",
  }),
  back: msg({
    message: "back",
    comment: "Face of a body part in the skin editor",
  }),
};
const COPY_PART: MessageDescriptor[] = [
  msg`Copy head`,
  msg`Copy body`,
  msg`Copy right arm`,
  msg`Copy left arm`,
  msg`Copy right leg`,
  msg`Copy left leg`,
];
const PART_HIDDEN: MessageDescriptor[] = [
  msg`Head is hidden. Show it to paint.`,
  msg`Body is hidden. Show it to paint.`,
  msg`Right arm is hidden. Show it to paint.`,
  msg`Left arm is hidden. Show it to paint.`,
  msg`Right leg is hidden. Show it to paint.`,
  msg`Left leg is hidden. Show it to paint.`,
];
const SHOW_ONLY_PART: MessageDescriptor[] = [
  msg`Show only the head`,
  msg`Show only the body`,
  msg`Show only the right arm`,
  msg`Show only the left arm`,
  msg`Show only the right leg`,
  msg`Show only the left leg`,
];
const SELECT_PART: MessageDescriptor[] = [
  msg`Select the head`,
  msg`Select the body`,
  msg`Select the right arm`,
  msg`Select the left arm`,
  msg`Select the right leg`,
  msg`Select the left leg`,
];
const DESELECT_PART: MessageDescriptor[] = [
  msg`Deselect the head`,
  msg`Deselect the body`,
  msg`Deselect the right arm`,
  msg`Deselect the left arm`,
  msg`Deselect the right leg`,
  msg`Deselect the left leg`,
];
const TURN_LIMB: Record<number, MessageDescriptor> = {
  2: msg`Turn the right arm`,
  3: msg`Turn the left arm`,
  4: msg`Turn the right leg`,
  5: msg`Turn the left leg`,
};

const CHANNELS = 4;
const SOLID = 255;
const SEEN_FROM = 128;
const DARKEST = 0.03;
const LIGHTEST = 0.97;
const GREY_BELOW = 0.12;
const HUE_STEPS = 2;
const SWATCH_SIDE = 24;
const SWATCH_GAP = 4;
const SWATCH_ROWS = 2;
const DRAGGED: Tool[] = ["pencil", "eraser", "lighten", "darken"];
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

export function layerChoices(): { value: Layer; label: string }[] {
  return LAYERS.map(({ value, label }) => ({ value, label: i18n._(label) }));
}

export function regionLabel(region: Region): string {
  const part = i18n._(PART_NAMES[region.part]);
  const face = i18n._(FACE_NAMES[region.face]);
  return region.outer
    ? t({
        message: `${part}, ${face}, outer layer`,
        comment: "Skin editor: the body part and its face under the pointer",
      })
    : t({
        message: `${part}, ${face}`,
        comment: "Skin editor: the body part and its face under the pointer",
      });
}

export function isOpen(region: Region, focus: Focus): boolean {
  return (
    focus.shown.has(region.part) &&
    (focus.layer === "both" || (focus.layer === "outer") === region.outer)
  );
}

export function isWhole(focus: Focus): boolean {
  return focus.layer === "both" && focus.shown.size === PART_COUNT;
}

export function paintsAlongADrag(tool: Tool): boolean {
  return DRAGGED.includes(tool);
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

export function rgbOf(hex: string): Rgb {
  const value = Number.parseInt(hex.slice(1), 16);
  return [value >> 16, (value >> 8) & 255, value & 255];
}

export function typedColour(text: string): string | null {
  const typed = /^#?([0-9a-f]{6}|[0-9a-f]{3})$/i.exec(text.trim());
  if (!typed) return null;
  const digits = typed[1].toLowerCase();
  return `#${digits.length === 3 ? [...digits].map((one) => one + one).join("") : digits}`;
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
  focus: Focus,
): { point: Point; region: Region }[] {
  const points: Point[] = [[x, y]];
  const twin = mirror ? mirroredAt(regions, x, y) : null;
  if (twin && (twin[0] !== x || twin[1] !== y)) points.push(twin);
  return points.flatMap((point) => {
    const region = regionAt(regions, ...point);
    return region && isOpen(region, focus) ? [{ point, region }] : [];
  });
}

export function marksAt(
  regions: Region[],
  point: Point,
  mirror: boolean,
  focus: Focus,
): Point[] {
  const first = regionAt(regions, ...point);
  if (!first || !isOpen(first, focus)) return [];
  return targetsOf(regions, ...point, mirror, focus).map(
    (target) => target.point,
  );
}

export function paintAt(
  pixels: Uint8ClampedArray,
  regions: Region[],
  [x, y]: Point,
  colour: string | null,
  mirror: boolean,
  focus: Focus = WHOLE_SKIN,
): boolean {
  let changed = false;
  for (const { point, region } of targetsOf(regions, x, y, mirror, focus)) {
    if (colour === null && !region.outer) continue;
    changed = put(pixels, ...point, colour) || changed;
  }
  return changed;
}

function floodOf(
  pixels: Uint8ClampedArray,
  region: Region,
  point: Point,
): Point[] {
  const [left, top, width, height] = region.area;
  const wanted = colourAt(pixels, ...point);
  const seen = new Set<number>();
  const found: Point[] = [];
  const waiting: Point[] = [point];
  while (waiting.length > 0) {
    const [x, y] = waiting.pop() as Point;
    const inside =
      x >= left && x < left + width && y >= top && y < top + height;
    const key = y * SHEET_SIDE + x;
    if (!inside || seen.has(key) || colourAt(pixels, x, y) !== wanted) continue;
    seen.add(key);
    found.push([x, y]);
    waiting.push([x + 1, y], [x - 1, y], [x, y + 1], [x, y - 1]);
  }
  return found;
}

export function fillAt(
  pixels: Uint8ClampedArray,
  regions: Region[],
  [x, y]: Point,
  colour: string,
  mirror: boolean,
  focus: Focus = WHOLE_SKIN,
): boolean {
  let changed = false;
  for (const { point, region } of targetsOf(regions, x, y, mirror, focus)) {
    if (colourAt(pixels, ...point) === colour) continue;
    for (const found of floodOf(pixels, region, point)) {
      changed = put(pixels, ...found, colour) || changed;
    }
  }
  return changed;
}

export function matchesOf(
  pixels: Uint8ClampedArray,
  regions: Region[],
  point: Point,
  focus: Focus = WHOLE_SKIN,
): Point[] {
  const from = regionAt(regions, ...point);
  const wanted = colourAt(pixels, ...point);
  if (!from || !isOpen(from, focus) || wanted === null) return [];
  const found: Point[] = [];
  for (const region of regions) {
    if (!isOpen(region, focus)) continue;
    const [left, top, width, height] = region.area;
    for (let y = top; y < top + height; y++) {
      for (let x = left; x < left + width; x++) {
        if (colourAt(pixels, x, y) === wanted) found.push([x, y]);
      }
    }
  }
  return found;
}

export function replaceAt(
  pixels: Uint8ClampedArray,
  regions: Region[],
  point: Point,
  colour: string,
  focus: Focus = WHOLE_SKIN,
): boolean {
  let changed = false;
  for (const found of matchesOf(pixels, regions, point, focus)) {
    changed = put(pixels, ...found, colour) || changed;
  }
  return changed;
}

export function previewOf(
  pixels: Uint8ClampedArray,
  regions: Region[],
  tool: Tool,
  point: Point,
  mirror: boolean,
  focus: Focus = WHOLE_SKIN,
): Point[] {
  if (tool === "replace") return matchesOf(pixels, regions, point, focus);
  if (tool !== "fill") return [];
  const seen = new Set<number>();
  return targetsOf(regions, ...point, mirror, focus)
    .flatMap((target) => floodOf(pixels, target.region, target.point))
    .filter(([x, y]) => {
      const key = y * SHEET_SIDE + x;
      if (seen.has(key)) return false;
      seen.add(key);
      return true;
    });
}

function toneOf([red, green, blue]: Rgb): [number, number, number] {
  const most = Math.max(red, green, blue) / 255;
  const least = Math.min(red, green, blue) / 255;
  const light = (most + least) / 2;
  const span = most - least;
  if (span === 0) return [0, 0, light];
  const strength = span / (1 - Math.abs(2 * light - 1));
  const hue =
    most === red / 255
      ? ((green - blue) / 255 / span + 6) % 6
      : most === green / 255
        ? (blue - red) / 255 / span + 2
        : (red - green) / 255 / span + 4;
  return [hue, strength, light];
}

export function shadeOf(colour: Rgb, by: number): Rgb {
  const [hue, strength, light] = toneOf(colour);
  const next = Math.max(DARKEST, Math.min(LIGHTEST, light + by));
  const chroma = (1 - Math.abs(2 * next - 1)) * strength;
  const second = chroma * (1 - Math.abs((hue % 2) - 1));
  const base = next - chroma / 2;
  const sixths: Rgb[] = [
    [chroma, second, 0],
    [second, chroma, 0],
    [0, chroma, second],
    [0, second, chroma],
    [second, 0, chroma],
    [chroma, 0, second],
  ];
  const [red, green, blue] = sixths[Math.min(5, Math.floor(hue))];
  return [
    Math.round((red + base) * 255),
    Math.round((green + base) * 255),
    Math.round((blue + base) * 255),
  ];
}

export function shadeAt(
  pixels: Uint8ClampedArray,
  regions: Region[],
  [x, y]: Point,
  by: number,
  mirror: boolean,
  shaded: Set<number>,
  focus: Focus = WHOLE_SKIN,
): boolean {
  let changed = false;
  for (const { point } of targetsOf(regions, x, y, mirror, focus)) {
    const at = (point[1] * SHEET_SIDE + point[0]) * CHANNELS;
    if (shaded.has(at) || pixels[at + 3] < SEEN_FROM) continue;
    shaded.add(at);
    const next = shadeOf([pixels[at], pixels[at + 1], pixels[at + 2]], by);
    changed = put(pixels, ...point, hexOf(...next)) || changed;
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

export function byTone(colours: string[]): string[] {
  const placed = colours.map((colour) => {
    const [hue, strength, light] = toneOf(rgbOf(colour));
    const family = strength < GREY_BELOW ? -1 : Math.floor(hue * HUE_STEPS);
    return { colour, family, light };
  });
  placed.sort(
    (one, other) =>
      one.family - other.family ||
      one.light - other.light ||
      one.colour.localeCompare(other.colour),
  );
  return placed.map(({ colour }) => colour);
}

export function shownColours(byUse: string[], width: number): string[] {
  const columns = Math.floor((width + SWATCH_GAP) / (SWATCH_SIDE + SWATCH_GAP));
  return byTone(byUse.slice(0, Math.max(0, columns) * SWATCH_ROWS));
}

export function usedLast(
  recent: string[],
  colour: string,
  limit: number,
): string[] {
  return [colour, ...recent.filter((one) => one !== colour)].slice(0, limit);
}

export function withPartsOf(
  own: Uint8ClampedArray,
  regions: Region[],
  theirs: Uint8ClampedArray,
  theirRegions: Region[],
  taken: Focus,
): Uint8ClampedArray {
  const mixed = new Uint8ClampedArray(own);
  for (const region of regions) {
    if (!isOpen(region, taken)) continue;
    const from = theirRegions.find(
      (one) =>
        one.part === region.part &&
        one.face === region.face &&
        one.outer === region.outer,
    );
    if (!from) continue;
    const [left, top, width, height] = region.area;
    const [fromLeft, fromTop, fromWidth] = from.area;
    for (let y = 0; y < height; y++) {
      for (let x = 0; x < width; x++) {
        const column =
          width === fromWidth
            ? x
            : Math.min(
                fromWidth - 1,
                Math.round((x * (fromWidth - 1)) / Math.max(1, width - 1)),
              );
        const source =
          ((fromTop + y) * SHEET_SIDE + fromLeft + column) * CHANNELS;
        const target = ((top + y) * SHEET_SIDE + left + x) * CHANNELS;
        mixed.set(theirs.subarray(source, source + CHANNELS), target);
      }
    }
  }
  return mixed;
}

export function takenLabel(parts: ReadonlySet<number>): string {
  if (parts.size === 0) return t`Copy parts`;
  if (parts.size === PART_COUNT) return t`Copy all`;
  if (parts.size > 1) {
    return plural(parts.size, { one: "Copy # part", other: "Copy # parts" });
  }
  const [only] = parts;
  return i18n._(COPY_PART[only]);
}

export function showOnlyLabel(part: number): string {
  return i18n._(SHOW_ONLY_PART[part]);
}

export function selectLabel(part: number, selected: boolean): string {
  return i18n._(selected ? DESELECT_PART[part] : SELECT_PART[part]);
}

export function turnLabel(limb: number): string {
  return i18n._(TURN_LIMB[limb]);
}

export function hoverLine(
  pixels: Uint8ClampedArray,
  regions: Region[],
  tool: Tool,
  point: Point,
  changing: number,
  focus: Focus = WHOLE_SKIN,
): string | null {
  const region = regionAt(regions, ...point);
  if (!region) return null;
  if (!focus.shown.has(region.part)) {
    return i18n._(PART_HIDDEN[region.part]);
  }
  if (!isOpen(region, focus)) {
    return region.outer
      ? t`The outer layer is hidden. Select it to paint.`
      : t`The base layer is hidden. Select it to paint.`;
  }
  if (tool === "eraser" && !region.outer) return i18n._(ERASER_HINT);
  const colour = colourAt(pixels, ...point);
  if (tool === "replace" && colour && changing > 0) {
    return isWhole(focus)
      ? plural(changing, {
          one: `Replace ${colour} on # pixel`,
          other: `Replace ${colour} on # pixels`,
        })
      : plural(changing, {
          one: `Replace ${colour} on # visible pixel`,
          other: `Replace ${colour} on # visible pixels`,
        });
  }
  return regionLabel(region);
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
