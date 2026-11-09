import type { vec3 } from "gl-matrix";
import { BlockState, Identifier, type BlockPos } from "deepslate/core";
import type { NbtCompound } from "deepslate/nbt";
import { Mesh } from "deepslate/render";
import { meshBytes, type SchematicView } from "../schematics";
import type { Look } from "../theme";
import {
  ALL_SHOWN,
  appearTimes,
  durationOf,
  frameOf,
  isBuilding,
  isLayered,
  layerCut,
  shapeOf,
  spanOf,
  standing,
  standingOn,
  steppedLayers,
  sunAt,
  timelineOf,
  type AnimatedBlock,
  type AnimationKind,
  type Standing,
  type Timeline,
} from "./animation";
import {
  boundsOf,
  castRay,
  centerOf,
  farOf,
  fitCamera,
  viewMatrix,
  type Camera,
  type Pick,
  type Ray,
} from "./camera";
import { copycatStateName, copycatTag, installCopycats } from "./copycats";
import type { BlockFinish, MaterialAt, OpaqueAt, Water } from "./lighting";
import { atlasOf, resourcesOf } from "./materials";
import { installParts, partsTag, swapTextures, textureSwaps } from "./parts";
import { blockShapes, WHOLE_BLOCK } from "./shapes";
import { BACKDROP, FLOOR_LINE, floorMesh, SceneRenderer } from "./stage";
import type { Box, Solids } from "./walking";

installCopycats();
installParts();

export interface Scene {
  built: Promise<void>;
  pick: (ray: Ray) => Pick | null;
  setHighlight: (name: string | null) => void;
  draw: (
    camera: Camera,
    width: number,
    height: number,
    floor?: boolean,
    opaque?: boolean,
  ) => void;
  /** Draws a point of an animation; the first one that hides blocks builds the meshes again with every face kept. */
  animate: (kind: AnimationKind, progress: number) => Promise<void>;
  /** Builds the meshes the usual way again, with culled faces and smooth lighting, once every block stands whole. */
  settle: () => Promise<void>;
  /** How many blocks stand at a point of a building animation, and the highest layer they reach; null for the others. */
  standingOf: (kind: AnimationKind, progress: number) => Standing | null;
  /** The point of a layered animation one layer up or down from `progress`, with the layers below standing whole and the next not begun; null for the others. */
  layerStep: (
    kind: AnimationKind,
    progress: number,
    by: number,
  ) => number | null;
  /** How long the animation runs at 1x, in seconds. */
  duration: (kind: AnimationKind) => number;
  setLit: (lit: boolean) => void;
  /** Colours the floor grid and the backdrop of an opaque frame for the look of the theme. */
  setLook: (look: Look) => void;
  solids: Solids;
  dispose: () => void;
}

interface Placed {
  pos: BlockPos;
  state: BlockState;
  palette: number;
  nbt?: NbtCompound;
}

interface Chunk {
  pos: vec3;
  blocks: Placed[];
}

const CHUNK = 8;
const FRAME_BUDGET_MS = 8;
const FLOOR_REACH = 1_000_000;
const FLOOR: Box = {
  min: [-FLOOR_REACH, -1, -FLOOR_REACH],
  max: [FLOOR_REACH, 0, FLOOR_REACH],
};
const PICK_REACH = 1000;
const DRY = 0;
const WET = 1;
const SOAKED = 2;
const WATER_TEXTURES = [
  "minecraft:block/water_still",
  "minecraft:block/water_flow",
];

function nextFrame(): Promise<void> {
  return new Promise((resolve) => requestAnimationFrame(() => resolve()));
}

export async function createScene(
  gl: WebGLRenderingContext,
  view: SchematicView,
  onBuilt?: () => void,
): Promise<Scene> {
  const [atlas, meshData] = await Promise.all([
    atlasOf(view.atlas),
    view.meshData ? meshBytes(view.meshData).catch(() => null) : null,
  ]);
  const translucent = new Set(view.translucent);
  const states = view.palette.map(
    (block) =>
      new BlockState(
        Identifier.parse(copycatStateName(block, translucent)),
        block.properties,
      ),
  );
  const named = view.palette.map(
    (block) => new BlockState(Identifier.parse(block.name), {}),
  );
  const soaked = view.palette.map(
    (block, index) =>
      block.properties.waterlogged === "true" && !named[index].isWaterlogged(),
  );
  const wet = named.map(
    (state, index) =>
      soaked[index] || (state.isWaterlogged() && !state.is("lava")),
  );
  const tags = view.palette.map(
    (block) => copycatTag(block) ?? partsTag(block),
  );
  const opaque = new Set(view.opaque);
  const hides = view.palette.map((block) => opaque.has(block.name));
  const [width, height, length] = view.size;
  const keyOf = (x: number, y: number, z: number) =>
    (x * height + y) * length + z;
  const rows = Math.ceil(height / CHUNK);
  const lanes = Math.ceil(length / CHUNK);
  const chunkKeyOf = (x: number, y: number, z: number) =>
    (x * rows + y) * lanes + z;
  const byKey = new Map<number, Placed>();
  const chunkMap = new Map<number, Chunk>();
  const opaqueGrid = new Uint8Array(width * height * length);
  const wetGrid = new Uint8Array(width * height * length);
  const materials = [...new Set(view.palette.map((block) => block.name))];
  const materialOf = view.palette.map((block) => materials.indexOf(block.name));
  const animated: AnimatedBlock[] = [];
  for (let at = 0; at + 3 < view.blocks.length; at += 4) {
    const [x, y, z, state] = view.blocks.slice(at, at + 4);
    animated.push({ x, y, z, material: materialOf[state] });
    const placed: Placed = {
      pos: [x, y, z],
      state: states[state],
      palette: state,
      nbt: tags[state],
    };
    byKey.set(keyOf(x, y, z), placed);
    if (hides[state]) opaqueGrid[keyOf(x, y, z)] = 1;
    if (wet[state]) wetGrid[keyOf(x, y, z)] = soaked[state] ? SOAKED : WET;
    const pos: vec3 = [
      Math.floor(x / CHUNK),
      Math.floor(y / CHUNK),
      Math.floor(z / CHUNK),
    ];
    const key = chunkKeyOf(pos[0], pos[1], pos[2]);
    let chunk = chunkMap.get(key);
    if (!chunk) {
      chunk = { pos, blocks: [] };
      chunkMap.set(key, chunk);
    }
    chunk.blocks.push(placed);
  }
  const chunks = [...chunkMap.values()];
  const materialAt: MaterialAt = (x, y, z) => {
    const placed = byKey.get(keyOf(x, y, z));
    return placed ? materialOf[placed.palette] : -1;
  };
  const extent = boundsOf(view);
  const center = centerOf(extent);
  await nextFrame();
  const resources = resourcesOf(view, atlas, meshData);
  const swaps = view.palette.map((block) =>
    textureSwaps(block.swappedTextures, resources),
  );
  const retexture: BlockFinish = (mesh, pos) => {
    const placed = byKey.get(keyOf(pos[0], pos[1], pos[2]));
    const swapped = placed && swaps[placed.palette];
    if (swapped && swapped.length > 0) swapTextures(mesh, swapped);
  };
  await nextFrame();
  const inside = (x: number, y: number, z: number) =>
    x >= 0 && y >= 0 && z >= 0 && x < width && y < height && z < length;
  let loose = false;
  let order: AnimationKind | null = null;
  let appear: Float32Array | null = null;
  let timeline: Timeline = timelineOf([], new Float32Array());
  let shownUpTo = ALL_SHOWN.build;
  const shape = shapeOf(animated);
  const topLayer = animated.reduce(
    (top, block) => Math.max(top, block.y + 1),
    0,
  );
  const standingAt = (key: number) =>
    appear === null || standing(appear[key], shownUpTo);

  function arrange(kind: AnimationKind): Timeline {
    if (order === kind) return timeline;
    order = kind;
    const times = appearTimes(kind, animated, view.size);
    const byCell = new Float32Array(width * height * length);
    animated.forEach(({ x, y, z }, at) => {
      byCell[keyOf(x, y, z)] = times[at];
    });
    timeline = timelineOf(animated, times);
    appear = byCell;
    renderer.setAppear(byCell);
    return timeline;
  }
  const opaqueAt: OpaqueAt = (x, y, z) =>
    inside(x, y, z) && opaqueGrid[keyOf(x, y, z)] === 1;
  const water: Water = {
    wetAt: (x, y, z) => inside(x, y, z) && wetGrid[keyOf(x, y, z)] !== DRY,
    soakedAt: (x, y, z) =>
      inside(x, y, z) && wetGrid[keyOf(x, y, z)] === SOAKED,
    tiles: WATER_TEXTURES.flatMap((id) => {
      const tile = view.textures[id];
      return tile ? [tile] : [];
    }),
  };
  const shapes = new Map<number, Box[]>();

  function shapesOf(index: number): Box[] {
    const known = shapes.get(index);
    if (known) return known;
    const found = blockShapes(view.palette[index], resources);
    shapes.set(index, found);
    return found;
  }

  const solids: Solids = (low, high) => {
    const found: Box[] = [];
    if (low[1] < 0) found.push(FLOOR);
    const x0 = Math.max(0, Math.floor(low[0]) - 1);
    const y0 = Math.max(0, Math.floor(low[1]) - 1);
    const z0 = Math.max(0, Math.floor(low[2]) - 1);
    const x1 = Math.min(width - 1, Math.floor(high[0]) + 1);
    const y1 = Math.min(height - 1, Math.floor(high[1]) + 1);
    const z1 = Math.min(length - 1, Math.floor(high[2]) + 1);
    for (let x = x0; x <= x1; x++) {
      for (let y = y0; y <= y1; y++) {
        for (let z = z0; z <= z1; z++) {
          const key = keyOf(x, y, z);
          const placed = byKey.get(key);
          if (!placed || !standingAt(key)) continue;
          for (const box of shapesOf(placed.palette)) {
            found.push({
              min: [box.min[0] + x, box.min[1] + y, box.min[2] + z],
              max: [box.max[0] + x, box.max[1] + y, box.max[2] + z],
            });
          }
        }
      }
    }
    return found;
  };
  let current: Chunk | null = null;
  const structure = {
    getSize: (): BlockPos => [width, height, length],
    getBlocks: () => current?.blocks ?? [],
    getBlock: (pos: BlockPos) =>
      inside(...pos) ? (byKey.get(keyOf(...pos)) ?? null) : null,
  };
  const renderer = new SceneRenderer(
    gl,
    structure,
    resources,
    { chunkSize: CHUNK, useInvisibleBlockBuffer: false },
    {
      extent,
      opaqueAt,
      materialAt,
      retexture,
      water,
      cellOf: keyOf,
      loose: () => loose,
    },
  );
  let theme: Look = "dark";
  const grid = floorMesh(gl, new Mesh(), width, length, FLOOR_LINE[theme]);
  (renderer as unknown as { gridMesh: Mesh }).gridMesh = grid;
  renderer.useFastMeshes(chunks.map((chunk) => chunk.pos));
  let disposed = false;
  const queue = new Set<Chunk>();
  let worker: Promise<void> | null = null;

  async function work() {
    while (queue.size > 0 && !disposed) {
      const started = performance.now();
      for (const chunk of queue) {
        queue.delete(chunk);
        current = chunk;
        renderer.updateStructureBuffers([chunk.pos]);
        if (performance.now() - started >= FRAME_BUDGET_MS) break;
      }
      current = null;
      onBuilt?.();
      if (queue.size > 0) await nextFrame();
    }
  }

  function build(list: Chunk[]): Promise<void> {
    for (const chunk of list) queue.add(chunk);
    if (!worker) {
      worker = work().finally(() => {
        worker = null;
      });
    }
    return worker;
  }

  await nextFrame();
  return {
    built: build(chunks),
    draw(camera, drawWidth, drawHeight, floor = false, opaque = false) {
      if (disposed) return;
      renderer.aspect = drawWidth / Math.max(1, drawHeight);
      renderer.far = farOf(camera);
      renderer.setViewport(0, 0, drawWidth, drawHeight);
      if (opaque) gl.clearColor(...BACKDROP[theme], 1);
      else gl.clearColor(0, 0, 0, 0);
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      const view = viewMatrix(camera, center);
      if (floor) renderer.drawGrid(view);
      renderer.drawStructure(view);
    },
    animate(kind, progress) {
      const frame = frameOf(kind, progress);
      const span = spanOf(kind, shape);
      if (isBuilding(kind)) arrange(kind);
      shownUpTo = frame.build;
      renderer.setAnimation({
        build: frame.build,
        span,
        explode: frame.explode,
      });
      renderer.setSun(frame.sun === null ? null : sunAt(frame.sun));
      const hiding = frame.build < 1 || frame.explode > 0;
      if (hiding && !loose) {
        loose = true;
        return build(chunks);
      }
      return worker ?? Promise.resolve();
    },
    settle() {
      if (!loose || shownUpTo < 1) return worker ?? Promise.resolve();
      loose = false;
      return build(chunks);
    },
    duration(kind) {
      return durationOf(kind, shape);
    },
    standingOf(kind, progress) {
      if (!isBuilding(kind)) return null;
      const { built, layer } = standingOn(
        arrange(kind),
        frameOf(kind, progress).build,
      );
      return { built, total: animated.length, layer, layers: topLayer };
    },
    layerStep(kind, progress, by) {
      if (!isLayered(kind)) return null;
      const steps = arrange(kind);
      const { layer } = standingOn(steps, frameOf(kind, progress).build);
      const cut = layerCut(steps, steppedLayers(steps, layer, by));
      return kind === "apart" ? 1 - cut : cut;
    },
    setLit(lit) {
      renderer.lit = lit;
    },
    pick(ray) {
      const hit = castRay(
        ray,
        [width, height, length],
        PICK_REACH,
        (x, y, z) => {
          const key = keyOf(x, y, z);
          const placed = byKey.get(key);
          if (!placed || !standingAt(key)) return [];
          const shapes = shapesOf(placed.palette);
          return shapes.length > 0 ? shapes : [WHOLE_BLOCK];
        },
      );
      if (!hit) return null;
      const placed = byKey.get(keyOf(hit[0], hit[1], hit[2]));
      if (!placed) return null;
      return { pos: hit, name: view.palette[placed.palette].name };
    },
    setHighlight(name) {
      renderer.highlight = name === null ? -1 : materials.indexOf(name);
    },
    setLook(look) {
      if (look === theme || disposed) return;
      theme = look;
      floorMesh(gl, grid, width, length, FLOOR_LINE[theme]);
    },
    solids,
    dispose() {
      disposed = true;
      renderer.dispose();
    },
  };
}

export async function renderThumbnail(
  view: SchematicView,
  width: number,
  height: number,
): Promise<string> {
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  const gl = canvas.getContext("webgl", { preserveDrawingBuffer: true });
  if (!gl) throw new Error("no WebGL for the thumbnail");
  try {
    const scene = await createScene(gl, view);
    await scene.built;
    scene.draw(fitCamera(boundsOf(view)), width, height);
    scene.dispose();
    return canvas.toDataURL("image/png");
  } finally {
    gl.getExtension("WEBGL_lose_context")?.loseContext();
  }
}
