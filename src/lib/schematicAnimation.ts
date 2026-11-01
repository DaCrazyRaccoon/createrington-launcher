export type BuildOrder =
  "layers" | "cannon" | "material" | "ripple" | "scatter";

export type AnimationKind = BuildOrder | "apart" | "exploded" | "sun";

/** One placed block as the animation orders it: its cell and its material's index. */
export interface AnimatedBlock {
  x: number;
  y: number;
  z: number;
  material: number;
}

/** What the renderer draws at one point of an animation. */
export interface AnimationFrame {
  /** Blocks whose appear time is below this are drawn; 2 draws every block whole. */
  build: number;
  /** How far the blocks have moved apart, 0 to 1. */
  explode: number;
  /** Where the sun stands, from 0 at sunrise to 1 at sunset, or null for the usual sun. */
  sun: number | null;
}

export const ALL_SHOWN: AnimationFrame = { build: 2, explode: 0, sun: null };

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
const NUMBER = new Intl.NumberFormat("en-US");

/** How many blocks stand at a point of a building animation, and the highest layer they reach. */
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

/** How long the animation runs at 1x, in seconds. */
export function durationOf(kind: AnimationKind, blocks: number): number {
  if (kind === "exploded") return EXPLODE_SECONDS;
  if (kind === "sun") return SUN_SECONDS;
  return Math.min(
    LONGEST_BUILD,
    Math.max(SHORTEST_BUILD, blocks * SECONDS_PER_BLOCK),
  );
}

/** The share of the timeline one block takes to drop into place. */
export function spanOf(kind: AnimationKind, blocks: number): number {
  return Math.min(0.5, BLOCK_SECONDS / durationOf(kind, blocks));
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
  size: [number, number, number],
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

/** Each block's appear time in the order the animation builds them, from 0 for the first to `1 - span` for the last, so the last one has landed at 1. */
export function appearTimes(
  kind: AnimationKind,
  blocks: AnimatedBlock[],
  size: [number, number, number],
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
  const last = Math.max(1, blocks.length - 1);
  const span = spanOf(kind, blocks.length);
  order.forEach((block, rank) => {
    times[block] = (rank / last) * (1 - span);
  });
  return times;
}

function easeInOut(t: number): number {
  return t * t * (3 - 2 * t);
}

/** What to draw at a point of the timeline, 0 at the start and 1 at the end. */
export function frameOf(kind: AnimationKind, progress: number): AnimationFrame {
  const at = Math.min(1, Math.max(0, progress));
  if (kind === "exploded") {
    const explode = at <= 0 || at >= 1 ? 0 : easeInOut(Math.sin(Math.PI * at));
    return { build: 2, explode, sun: null };
  }
  if (kind === "sun") return { build: 2, explode: 0, sun: at };
  if (kind === "apart") return { build: 1 - at, explode: 0, sun: null };
  return { build: at, explode: 0, sun: null };
}

/** The sun's direction at a point of the day, from 0 at sunrise to 1 at sunset. */
export function sunAt(day: number): [number, number, number] {
  const angle = Math.PI * (SUNRISE + SUN_ARC * Math.min(1, Math.max(0, day)));
  const x = Math.cos(angle);
  const y = Math.sin(angle);
  const length = Math.hypot(x, y, SUN_SIDEWAYS);
  return [x / length, y / length, SUN_SIDEWAYS / length];
}

/** What the playback bar says beside the timeline: the layer, the blocks standing, the time of day, or how far along. */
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
  if (standing === null) return `${Math.round(progress * 100)}%`;
  if (isLayered(kind)) return `Layer ${standing.layer} / ${standing.layers}`;
  return `${NUMBER.format(standing.built)} / ${NUMBER.format(standing.total)}`;
}

/** Whether a block with this appear time stands at that point of the animation. */
export function standing(appear: number, build: number): boolean {
  return appear < build;
}
