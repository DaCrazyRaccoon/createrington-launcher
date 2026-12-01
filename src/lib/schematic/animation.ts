import { t } from "@lingui/core/macro";
import { numberLabel } from "../format";
import { clamp01, smoothstep, type Vec3 } from "./vectors";

export type BuildOrder =
  "layers" | "cannon" | "material" | "ripple" | "scatter";

export type AnimationKind = BuildOrder | "apart" | "exploded" | "sun";

export interface AnimatedBlock {
  x: number;
  y: number;
  z: number;
  material: number;
}

export interface AnimationFrame {
  build: number;
  explode: number;
  sun: number | null;
}

export const BUILT = 2;

export const ALL_SHOWN: AnimationFrame = {
  build: BUILT,
  explode: 0,
  sun: null,
};

const BLOCK_SECONDS = 0.45;
const SECONDS_PER_BLOCK = 0.012;
const SHORTEST_BUILD = 6;
const LONGEST_BUILD = 45;
const EXPLODE_SECONDS = 6;
const SUN_SECONDS = 14;
const SUNRISE = 0.08;
const SUN_ARC = 0.84;
const SUN_SIDEWAYS = 0.35;
const FIRST_HOUR = 6;
const DAY_HOURS = 12;
const SHARE: Intl.NumberFormatOptions = {
  style: "percent",
  maximumFractionDigits: 0,
  useGrouping: false,
};

export interface Standing {
  built: number;
  total: number;
  layer: number;
  layers: number;
}

const LAYERED: ReadonlySet<AnimationKind> = new Set([
  "layers",
  "cannon",
  "apart",
]);

export function isBuilding(kind: AnimationKind): boolean {
  return kind !== "exploded" && kind !== "sun";
}

export function isLayered(kind: AnimationKind): boolean {
  return LAYERED.has(kind);
}

export interface Shape {
  blocks: number;
  layers: number;
}

export function shapeOf(blocks: AnimatedBlock[]): Shape {
  return {
    blocks: blocks.length,
    layers: new Set(blocks.map((block) => block.y)).size,
  };
}

export function durationOf(kind: AnimationKind, shape: Shape): number {
  if (kind === "exploded") return EXPLODE_SECONDS;
  if (kind === "sun") return SUN_SECONDS;
  const flow = Math.min(
    LONGEST_BUILD,
    Math.max(SHORTEST_BUILD, shape.blocks * SECONDS_PER_BLOCK),
  );
  const pauses = isLayered(kind) ? Math.max(0, shape.layers - 1) : 0;
  return flow + pauses * BLOCK_SECONDS;
}

export function spanOf(kind: AnimationKind, shape: Shape): number {
  return Math.min(0.5, BLOCK_SECONDS / durationOf(kind, shape));
}

function scatter(x: number, y: number, z: number): number {
  let hash =
    Math.imul(x, 73856093) ^ Math.imul(y, 19349663) ^ Math.imul(z, 83492791);
  hash = Math.imul(hash ^ (hash >>> 16), 0x45d9f3b);
  hash ^= hash >>> 16;
  return (hash >>> 0) / 0x100000000;
}

function keysOf(
  kind: AnimationKind,
  blocks: AnimatedBlock[],
  size: Vec3,
): number[][] {
  const [width, , length] = size;
  if (kind === "cannon") {
    return blocks.map(({ x, y, z }) => [y, z, z % 2 === 0 ? x : width - 1 - x]);
  }
  if (kind === "material") {
    const counts = new Map<number, number>();
    for (const block of blocks) {
      counts.set(block.material, (counts.get(block.material) ?? 0) + 1);
    }
    return blocks.map(({ x, y, z, material }) => [
      -(counts.get(material) ?? 0),
      material,
      y,
      scatter(x, y, z),
    ]);
  }
  if (kind === "ripple") {
    const middleX = width / 2;
    const middleZ = length / 2;
    return blocks.map(({ x, y, z }) => [
      Math.hypot(x + 0.5 - middleX, z + 0.5 - middleZ),
      y,
      scatter(x, y, z),
    ]);
  }
  if (kind === "scatter") {
    return blocks.map(({ x, y, z }) => [scatter(x, y, z)]);
  }
  return blocks.map(({ x, y, z }) => [y, scatter(x, y, z)]);
}

export function appearTimes(
  kind: AnimationKind,
  blocks: AnimatedBlock[],
  size: Vec3,
): Float32Array {
  const times = new Float32Array(blocks.length);
  if (blocks.length === 0) return times;
  const keys = keysOf(kind, blocks, size);
  const order = blocks.map((_, index) => index);
  order.sort((one, other) => {
    const a = keys[one];
    const b = keys[other];
    for (let at = 0; at < a.length; at++) {
      if (a[at] !== b[at]) return a[at] - b[at];
    }
    return one - other;
  });
  const shape = shapeOf(blocks);
  const span = spanOf(kind, shape);
  const pauses = isLayered(kind) ? shape.layers - 1 : 0;
  const step = (1 - span - pauses * span) / Math.max(1, blocks.length - 1);
  let layer = 0;
  order.forEach((block, rank) => {
    if (
      pauses > 0 &&
      rank > 0 &&
      blocks[block].y !== blocks[order[rank - 1]].y
    ) {
      layer++;
    }
    times[block] = rank * step + layer * span;
  });
  return times;
}

export interface Timeline {
  times: Float32Array;
  layers: Int32Array;
}

export function timelineOf(
  blocks: AnimatedBlock[],
  times: Float32Array,
): Timeline {
  const order = blocks.map((_, index) => index);
  order.sort((one, other) => times[one] - times[other]);
  return {
    times: Float32Array.from(order, (at) => times[at]),
    layers: Int32Array.from(order, (at) => blocks[at].y),
  };
}

function standingCount(timeline: Timeline, build: number): number {
  let low = 0;
  let high = timeline.times.length;
  while (low < high) {
    const middle = (low + high) >> 1;
    if (isStanding(timeline.times[middle], build)) low = middle + 1;
    else high = middle;
  }
  return low;
}

export function builtAt(
  timeline: Timeline,
  build: number,
): { built: number; layer: number } {
  const built = standingCount(timeline, build);
  return { built, layer: built > 0 ? timeline.layers[built - 1] + 1 : 0 };
}

export function layerCut(timeline: Timeline, layers: number): number {
  const next = timeline.layers.findIndex((y) => y >= layers);
  return next < 0 ? 1 : timeline.times[next];
}

export function steppedLayers(
  timeline: Timeline,
  layers: number,
  by: number,
): number {
  const heights = [...new Set(timeline.layers)].sort((a, b) => a - b);
  if (by > 0) {
    const next = heights.find((y) => y >= layers);
    return next === undefined ? layers : next + 1;
  }
  const below = heights.filter((y) => y < layers - 1);
  return below.length > 0 ? below[below.length - 1] + 1 : 0;
}

export function frameOf(kind: AnimationKind, progress: number): AnimationFrame {
  const at = clamp01(progress);
  if (kind === "exploded") {
    const explode = at <= 0 || at >= 1 ? 0 : smoothstep(Math.sin(Math.PI * at));
    return { build: BUILT, explode, sun: null };
  }
  if (kind === "sun") return { build: BUILT, explode: 0, sun: at };
  if (kind === "apart") return { build: 1 - at, explode: 0, sun: null };
  return { build: at, explode: 0, sun: null };
}

export function sunAt(day: number): Vec3 {
  const angle = Math.PI * (SUNRISE + SUN_ARC * clamp01(day));
  const x = Math.cos(angle);
  const y = Math.sin(angle);
  const length = Math.hypot(x, y, SUN_SIDEWAYS);
  return [x / length, y / length, SUN_SIDEWAYS / length];
}

export function playbackLabel(
  kind: AnimationKind,
  progress: number,
  standing: Standing | null,
): string {
  if (kind === "sun") {
    const minutes = Math.round((FIRST_HOUR + DAY_HOURS * progress) * 60);
    const hours = String(Math.floor(minutes / 60)).padStart(2, "0");
    return `${hours}:${String(minutes % 60).padStart(2, "0")}`;
  }
  if (standing === null) return numberLabel(progress, SHARE);
  const { layer, layers } = standing;
  if (isLayered(kind)) return t`Layer ${layer} / ${layers}`;
  const built = numberLabel(standing.built);
  const total = numberLabel(standing.total);
  return t({
    message: `${built} / ${total}`,
    comment: "Schematic viewer: blocks placed so far, of all blocks",
  });
}

export function isStanding(appear: number, build: number): boolean {
  return appear < build;
}
