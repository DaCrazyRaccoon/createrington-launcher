import { mat4, type vec3 } from "gl-matrix";
import { BlockState, Identifier, type BlockPos } from "deepslate/core";
import type { NbtCompound } from "deepslate/nbt";
import {
  BlockDefinition,
  BlockModel,
  Mesh,
  type Resources,
} from "deepslate/render";
import { copycatBoxes, copycatTag, installCopycats } from "./copycats";
import {
  SunlitRenderer,
  type MaterialAt,
  type OpaqueAt,
} from "./schematicLighting";
import type { SchematicView } from "./schematics";
import type { Box, Solids } from "./walking";

installCopycats();

export interface Orbit {
  kind: "orbit";
  yaw: number;
  pitch: number;
  distance: number;
}

export interface Flight {
  kind: "flight";
  yaw: number;
  pitch: number;
  position: [number, number, number];
}

export type Camera = Orbit | Flight;

export interface Headings {
  forward: [number, number, number];
  right: [number, number, number];
}

export interface Bounds {
  low: [number, number, number];
  high: [number, number, number];
}

export interface Ray {
  origin: [number, number, number];
  direction: [number, number, number];
}

export interface Pick {
  pos: [number, number, number];
  name: string;
}

export interface Scene {
  built: Promise<void>;
  pick: (ray: Ray) => Pick | null;
  setHighlight: (name: string | null) => void;
  setXray: (on: boolean) => void;
  draw: (
    camera: Camera,
    width: number,
    height: number,
    floor?: boolean,
    opaque?: boolean,
  ) => void;
  showLayers: (top: number) => Promise<void>;
  setLit: (lit: boolean) => void;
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

interface ModelElements {
  elements?: { from: number[]; to: number[] }[];
}

const FIELD_OF_VIEW = (70 * Math.PI) / 180;
const NEAR = 0.1;
const MIN_FAR = 500;
const CHUNK = 8;
const FRAME_BUDGET_MS = 8;
const LAYER_REACH = 2;
const TRANSLUCENT_COPYCAT = "/translucent";
const NO_COLLISION =
  /(^|_)(grass|fern|torch|rail|sign|banner|button|lever|pressure_plate|wire|tripwire|hook|vine|vines|kelp|seagrass|water|lava|bush|lily_pad|roots|sprouts|fungus|mushroom|wart|leaf_litter|cobweb|ladder|scaffolding|tulip|orchid|dandelion|poppy|bluet|allium|lilac|peony|cornflower|daisy|lily_of_the_valley|torchflower|pitcher_plant|sunflower|bamboo|sugar_cane|wheat|carrots|potatoes|beetroots|cocoa|stem|flower|pickle|fire|portal|light|structure_void|barrier|air)$/;
const FLOOR_REACH = 1_000_000;
const FLOOR: Box = {
  min: [-FLOOR_REACH, -1, -FLOOR_REACH],
  max: [FLOOR_REACH, 0, FLOOR_REACH],
};
const WHOLE_BLOCK: Box = { min: [0, 0, 0], max: [1, 1, 1] };
const FLOOR_LINE: [number, number, number] = [0.28, 0.28, 0.32];
const BACKDROP: [number, number, number] = [15 / 255, 15 / 255, 19 / 255];
const PICK_REACH = 1000;
const FLOOR_MARGIN = 32;
const START_YAW = 0.75;
const START_PITCH = 0.5;
const FIT = 0.72;

class SceneRenderer extends SunlitRenderer {
  aspect?: number;
  far?: number;

  protected getPerspective(): mat4 {
    const projection = mat4.create();
    mat4.perspective(
      projection,
      FIELD_OF_VIEW,
      this.aspect ?? 1,
      NEAR,
      this.far ?? MIN_FAR,
    );
    return projection;
  }
}

export function boundsOf(view: SchematicView): Bounds {
  const low: [number, number, number] = [Infinity, Infinity, Infinity];
  const high: [number, number, number] = [-Infinity, -Infinity, -Infinity];
  for (let at = 0; at + 3 < view.blocks.length; at += 4) {
    for (let axis = 0; axis < 3; axis++) {
      const value = view.blocks[at + axis];
      low[axis] = Math.min(low[axis], value);
      high[axis] = Math.max(high[axis], value + 1);
    }
  }
  if (low[0] === Infinity) return { low: [0, 0, 0], high: [...view.size] };
  return { low, high };
}

export function centerOf(bounds: Bounds): [number, number, number] {
  return [0, 1, 2].map(
    (axis) => (bounds.low[axis] + bounds.high[axis]) / 2,
  ) as [number, number, number];
}

export function fitCamera(bounds: Bounds): Orbit {
  const sides = [0, 1, 2].map((axis) => bounds.high[axis] - bounds.low[axis]);
  const radius = Math.max(1, Math.hypot(...sides) / 2);
  return {
    kind: "orbit",
    yaw: START_YAW,
    pitch: START_PITCH,
    distance: (radius / Math.sin(FIELD_OF_VIEW / 2)) * FIT,
  };
}

export function viewMatrix(
  camera: Camera,
  center: [number, number, number],
): mat4 {
  const view = mat4.create();
  if (camera.kind === "orbit") {
    mat4.translate(view, view, [0, 0, -camera.distance]);
    mat4.rotateX(view, view, camera.pitch);
    mat4.rotateY(view, view, camera.yaw);
    mat4.translate(view, view, [-center[0], -center[1], -center[2]]);
  } else {
    const [x, y, z] = camera.position;
    mat4.rotateX(view, view, camera.pitch);
    mat4.rotateY(view, view, camera.yaw);
    mat4.translate(view, view, [-x, -y, -z]);
  }
  return view;
}

export function lookDirection(camera: {
  yaw: number;
  pitch: number;
}): [number, number, number] {
  return [
    Math.sin(camera.yaw) * Math.cos(camera.pitch),
    -Math.sin(camera.pitch),
    -Math.cos(camera.yaw) * Math.cos(camera.pitch),
  ];
}

export function headingsOf(camera: { yaw: number }): Headings {
  return {
    forward: [Math.sin(camera.yaw), 0, -Math.cos(camera.yaw)],
    right: [Math.cos(camera.yaw), 0, Math.sin(camera.yaw)],
  };
}

export function takeOff(
  orbit: Orbit,
  center: [number, number, number],
): Flight {
  const look = lookDirection(orbit);
  return {
    kind: "flight",
    yaw: orbit.yaw,
    pitch: orbit.pitch,
    position: [
      center[0] - look[0] * orbit.distance,
      center[1] - look[1] * orbit.distance,
      center[2] - look[2] * orbit.distance,
    ],
  };
}

export function approach(
  current: number,
  target: number,
  seconds: number,
  timeConstant: number,
): number {
  return current + (target - current) * (1 - Math.exp(-seconds / timeConstant));
}

export function rayOf(
  camera: Camera,
  center: [number, number, number],
  width: number,
  height: number,
  px: number,
  py: number,
): Ray {
  const inverse = mat4.invert(mat4.create(), viewMatrix(camera, center));
  if (!inverse) {
    return { origin: center, direction: lookDirection(camera) };
  }
  const half = Math.tan(FIELD_OF_VIEW / 2);
  const aspect = width / Math.max(1, height);
  const ndcX = (px / Math.max(1, width)) * 2 - 1;
  const ndcY = 1 - (py / Math.max(1, height)) * 2;
  const origin = vec3Transform([0, 0, 0], inverse);
  const ahead = vec3Transform([ndcX * half * aspect, ndcY * half, -1], inverse);
  const direction: [number, number, number] = [
    ahead[0] - origin[0],
    ahead[1] - origin[1],
    ahead[2] - origin[2],
  ];
  const length = Math.hypot(...direction) || 1;
  return {
    origin,
    direction: [
      direction[0] / length,
      direction[1] / length,
      direction[2] / length,
    ],
  };
}

function hitBox(ray: Ray, box: Box): number | null {
  let near = 0;
  let far = Infinity;
  for (let axis = 0; axis < 3; axis++) {
    const d = ray.direction[axis];
    const o = ray.origin[axis];
    if (Math.abs(d) < 1e-9) {
      if (o < box.min[axis] || o > box.max[axis]) return null;
      continue;
    }
    let enter = (box.min[axis] - o) / d;
    let leave = (box.max[axis] - o) / d;
    if (enter > leave) [enter, leave] = [leave, enter];
    near = Math.max(near, enter);
    far = Math.min(far, leave);
    if (near > far) return null;
  }
  return near;
}

/** Walks the ray cell by cell through a grid of `size` and answers the first cell whose boxes it hits, within `reach`. */
export function castRay(
  ray: Ray,
  size: [number, number, number],
  reach: number,
  boxesAt: (x: number, y: number, z: number) => Box[],
): [number, number, number] | null {
  const whole: Box = { min: [0, 0, 0], max: size };
  const entry = hitBox(ray, whole);
  if (entry === null || entry > reach) return null;
  const at = entry + 1e-6;
  const point = [0, 1, 2].map(
    (axis) => ray.origin[axis] + ray.direction[axis] * at,
  );
  const cell = point.map((value, axis) =>
    Math.min(size[axis] - 1, Math.max(0, Math.floor(value))),
  );
  const step = ray.direction.map((d) => (d > 0 ? 1 : d < 0 ? -1 : 0));
  const tDelta = ray.direction.map((d) =>
    d === 0 ? Infinity : Math.abs(1 / d),
  );
  const tMax = ray.direction.map((d, axis) => {
    if (d === 0) return Infinity;
    const edge = cell[axis] + (d > 0 ? 1 : 0);
    return (edge - ray.origin[axis]) / d;
  });
  let travelled = entry;
  while (travelled <= reach) {
    let nearest = Infinity;
    for (const box of boxesAt(cell[0], cell[1], cell[2])) {
      const placed: Box = {
        min: [box.min[0] + cell[0], box.min[1] + cell[1], box.min[2] + cell[2]],
        max: [box.max[0] + cell[0], box.max[1] + cell[1], box.max[2] + cell[2]],
      };
      const hit = hitBox(ray, placed);
      if (hit !== null && hit < nearest) nearest = hit;
    }
    if (nearest <= reach) return [cell[0], cell[1], cell[2]];
    let axis = 0;
    if (tMax[1] < tMax[axis]) axis = 1;
    if (tMax[2] < tMax[axis]) axis = 2;
    travelled = tMax[axis];
    cell[axis] += step[axis];
    tMax[axis] += tDelta[axis];
    if (cell[axis] < 0 || cell[axis] >= size[axis]) return null;
  }
  return null;
}

export function farOf(camera: Camera): number {
  return camera.kind === "orbit"
    ? Math.max(MIN_FAR, camera.distance * 4)
    : MIN_FAR;
}

async function atlasOf(url: string): Promise<ImageData> {
  const image = new Image();
  image.src = url;
  await image.decode();
  const canvas = document.createElement("canvas");
  canvas.width = image.naturalWidth;
  canvas.height = image.naturalHeight;
  const context = canvas.getContext("2d");
  if (!context) throw new Error("no 2d context for the texture atlas");
  context.drawImage(image, 0, 0);
  return context.getImageData(0, 0, canvas.width, canvas.height);
}

function resourcesOf(view: SchematicView, atlas: ImageData): Resources {
  const definitions = new Map<string, BlockDefinition>();
  for (const [id, json] of Object.entries(view.blockstates)) {
    definitions.set(id, BlockDefinition.fromJson(json));
  }
  const models = new Map<string, BlockModel>();
  for (const [id, json] of Object.entries(view.models)) {
    models.set(id, BlockModel.fromJson(json));
  }
  const modelOf = (id: Identifier) => models.get(id.toString()) ?? null;
  for (const model of models.values())
    model.flatten({ getBlockModel: modelOf });
  const opaque = new Set(view.opaque);
  const translucent = new Set(view.translucent);
  const missingTile = 16 / atlas.width;
  return {
    getBlockDefinition: (id) => definitions.get(id.toString()) ?? null,
    getBlockModel: modelOf,
    getTextureAtlas: () => atlas,
    getTextureUV: (id) =>
      view.textures[id.toString()] ?? [0, 0, missingTile, missingTile],
    getPixelSize: () => 1 / atlas.width,
    getBlockFlags: (id) => ({
      opaque: opaque.has(id.toString()),
      semi_transparent:
        translucent.has(id.toString()) || id.path.endsWith(TRANSLUCENT_COPYCAT),
    }),
    getBlockProperties: () => null,
    getDefaultBlockProperties: () => null,
  };
}

function nextFrame(): Promise<void> {
  return new Promise((resolve) => requestAnimationFrame(() => resolve()));
}

function floorMesh(
  gl: WebGLRenderingContext,
  width: number,
  length: number,
): Mesh {
  const mesh = new Mesh();
  const margin = Math.max(FLOOR_MARGIN, Math.max(width, length));
  for (let x = -margin; x <= width + margin; x++) {
    mesh.addLine(x, 0, -margin, x, 0, length + margin, FLOOR_LINE);
  }
  for (let z = -margin; z <= length + margin; z++) {
    mesh.addLine(-margin, 0, z, width + margin, 0, z, FLOOR_LINE);
  }
  return mesh.rebuild(gl, { pos: true, color: true });
}

function elementBox(
  from: number[],
  to: number[],
  turnX: number,
  turnY: number,
): Box | null {
  const transform = mat4.create();
  mat4.translate(transform, transform, [0.5, 0.5, 0.5]);
  mat4.rotateY(transform, transform, -(turnY * Math.PI) / 180);
  mat4.rotateX(transform, transform, -(turnX * Math.PI) / 180);
  mat4.translate(transform, transform, [-0.5, -0.5, -0.5]);
  const min: [number, number, number] = [Infinity, Infinity, Infinity];
  const max: [number, number, number] = [-Infinity, -Infinity, -Infinity];
  for (const corner of [from, to]) {
    for (const other of [from, to]) {
      for (const third of [from, to]) {
        const point = [corner[0] / 16, other[1] / 16, third[2] / 16] as [
          number,
          number,
          number,
        ];
        const turned = vec3Transform(point, transform);
        for (let axis = 0; axis < 3; axis++) {
          min[axis] = Math.min(min[axis], turned[axis]);
          max[axis] = Math.max(max[axis], turned[axis]);
        }
      }
    }
  }
  const thin = [0, 1, 2].some((axis) => max[axis] - min[axis] < 1 / 32);
  return thin ? null : { min, max };
}

function vec3Transform(
  point: [number, number, number],
  transform: mat4,
): [number, number, number] {
  const [x, y, z] = point;
  return [
    transform[0] * x + transform[4] * y + transform[8] * z + transform[12],
    transform[1] * x + transform[5] * y + transform[9] * z + transform[13],
    transform[2] * x + transform[6] * y + transform[10] * z + transform[14],
  ];
}

function blockShapes(
  block: SchematicView["palette"][number],
  tag: NbtCompound | undefined,
  resources: Resources,
): Box[] {
  if (tag) return copycatBoxes(block, resources);
  const id = Identifier.parse(block.name);
  if (NO_COLLISION.test(id.path)) return [];
  const definition = resources.getBlockDefinition(id);
  if (!definition) return [WHOLE_BLOCK];
  let variants;
  try {
    variants = definition.getModelVariants(block.properties);
  } catch {
    return [WHOLE_BLOCK];
  }
  const boxes: Box[] = [];
  let described = false;
  for (const variant of variants) {
    const model = resources.getBlockModel(Identifier.parse(variant.model));
    const elements = (model as ModelElements | null)?.elements;
    if (!elements) continue;
    described = true;
    for (const element of elements) {
      const box = elementBox(
        element.from,
        element.to,
        variant.x ?? 0,
        variant.y ?? 0,
      );
      if (box) boxes.push(box);
    }
  }
  return described ? boxes : [WHOLE_BLOCK];
}

export async function createScene(
  gl: WebGLRenderingContext,
  view: SchematicView,
  onBuilt?: () => void,
): Promise<Scene> {
  const atlas = await atlasOf(view.atlas);
  const translucent = new Set(view.translucent);
  const states = view.palette.map((block) => {
    const seeThrough = Object.values(block.materials).some((material) =>
      translucent.has(material.name),
    );
    const name = seeThrough
      ? `${block.name}${TRANSLUCENT_COPYCAT}`
      : block.name;
    return new BlockState(Identifier.parse(name), block.properties);
  });
  const tags = view.palette.map(copycatTag);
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
  for (let at = 0; at + 3 < view.blocks.length; at += 4) {
    const [x, y, z, state] = view.blocks.slice(at, at + 4);
    const placed: Placed = {
      pos: [x, y, z],
      state: states[state],
      palette: state,
      nbt: tags[state],
    };
    byKey.set(keyOf(x, y, z), placed);
    if (hides[state]) opaqueGrid[keyOf(x, y, z)] = 1;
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
  const materials = [...new Set(view.palette.map((block) => block.name))];
  const materialOf = view.palette.map((block) => materials.indexOf(block.name));
  const materialAt: MaterialAt = (x, y, z) => {
    const placed = byKey.get(keyOf(x, y, z));
    return placed ? materialOf[placed.palette] : -1;
  };
  const extent = boundsOf(view);
  const center = centerOf(extent);
  await nextFrame();
  const resources = resourcesOf(view, atlas);
  await nextFrame();
  const opaqueAt: OpaqueAt = (x, y, z) =>
    x >= 0 &&
    y >= 0 &&
    z >= 0 &&
    x < width &&
    y < top &&
    z < length &&
    opaqueGrid[keyOf(x, y, z)] === 1;
  const shapes = new Map<number, Box[]>();

  function shapesOf(index: number): Box[] {
    const known = shapes.get(index);
    if (known) return known;
    const found = blockShapes(view.palette[index], tags[index], resources);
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
    const y1 = Math.min(top - 1, Math.floor(high[1]) + 1);
    const z1 = Math.min(length - 1, Math.floor(high[2]) + 1);
    for (let x = x0; x <= x1; x++) {
      for (let y = y0; y <= y1; y++) {
        for (let z = z0; z <= z1; z++) {
          const placed = byKey.get(keyOf(x, y, z));
          if (!placed) continue;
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
  let top = height;
  let current: Chunk | null = null;
  const structure = {
    getSize: (): BlockPos => [width, height, length],
    getBlocks: () =>
      current ? current.blocks.filter((placed) => placed.pos[1] < top) : [],
    getBlock: (pos: BlockPos) => {
      const [x, y, z] = pos;
      if (x < 0 || y < 0 || z < 0 || x >= width || y >= top || z >= length) {
        return null;
      }
      return byKey.get(keyOf(x, y, z)) ?? null;
    },
  };
  const renderer = new SceneRenderer(
    gl,
    structure,
    resources,
    { chunkSize: CHUNK, useInvisibleBlockBuffer: false },
    { extent, opaqueAt, materialAt },
  );
  (renderer as unknown as { gridMesh: Mesh }).gridMesh = floorMesh(
    gl,
    width,
    length,
  );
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
      if (opaque) gl.clearColor(...BACKDROP, 1);
      else gl.clearColor(0, 0, 0, 0);
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      const view = viewMatrix(camera, center);
      if (floor) renderer.drawGrid(view);
      renderer.drawStructure(view);
    },
    showLayers(layers) {
      const next = Math.max(1, Math.min(height, layers));
      if (next === top) return worker ?? Promise.resolve();
      const lowest = Math.max(0, Math.min(top, next) - LAYER_REACH);
      const highest = Math.min(height - 1, Math.max(top, next) - 1);
      top = next;
      const lowRow = Math.floor(lowest / CHUNK);
      const highRow = Math.floor(highest / CHUNK);
      return build(
        chunks.filter(
          (chunk) => chunk.pos[1] >= lowRow && chunk.pos[1] <= highRow,
        ),
      );
    },
    setLit(lit) {
      renderer.lit = lit;
    },
    pick(ray) {
      const hit = castRay(ray, [width, top, length], PICK_REACH, (x, y, z) => {
        const placed = byKey.get(keyOf(x, y, z));
        if (!placed) return [];
        const shapes = shapesOf(placed.palette);
        return shapes.length > 0 ? shapes : [WHOLE_BLOCK];
      });
      if (!hit) return null;
      const placed = byKey.get(keyOf(hit[0], hit[1], hit[2]));
      if (!placed) return null;
      return { pos: hit, name: view.palette[placed.palette].name };
    },
    setHighlight(name) {
      renderer.highlight = name === null ? -1 : materials.indexOf(name);
    },
    setXray(on) {
      renderer.xray = on;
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
