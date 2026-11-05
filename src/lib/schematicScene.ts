import { mat4, type vec3 } from "gl-matrix";
import { BlockState, Identifier, type BlockPos } from "deepslate/core";
import type { NbtCompound } from "deepslate/nbt";
import {
  BlockDefinition,
  BlockModel,
  Mesh,
  type Resources,
} from "deepslate/render";
import {
  copycatBoxes,
  copycatStateName,
  copycatTag,
  installCopycats,
  isCopycat,
  TRANSLUCENT_COPYCAT,
} from "./copycats";
import {
  installParts,
  meshPieces,
  partsTag,
  swapTextures,
  textureSwaps,
  variantTransform,
  type MeshResources,
} from "./parts";
import {
  boundsOf,
  castRay,
  centerOf,
  farOf,
  FIELD_OF_VIEW,
  fitCamera,
  MIN_FAR,
  vec3Transform,
  viewMatrix,
  type Camera,
  type Pick,
  type Ray,
} from "./schematicCamera";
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
} from "./schematicAnimation";
import {
  SunlitRenderer,
  type BlockFinish,
  type MaterialAt,
  type OpaqueAt,
  type Water,
} from "./schematicLighting";
import { atlasBytes, meshBytes, type SchematicView } from "./schematics";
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
  /** Colours the floor grid and the backdrop of an opaque frame for the dark or the light theme. */
  setDark: (dark: boolean) => void;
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

const NEAR = 0.1;
const CHUNK = 8;
const FRAME_BUDGET_MS = 8;
const NO_COLLISION =
  /(^|_)(grass|fern|torch|rail|sign|banner|button|lever|pressure_plate|wire|tripwire|hook|vine|vines|kelp|seagrass|water|lava|bush|lily_pad|roots|sprouts|fungus|mushroom|wart|leaf_litter|cobweb|ladder|scaffolding|tulip|orchid|dandelion|poppy|bluet|allium|lilac|peony|cornflower|daisy|lily_of_the_valley|torchflower|pitcher_plant|sunflower|bamboo|sugar_cane|wheat|carrots|potatoes|beetroots|cocoa|stem|flower|pickle|fire|portal|light|structure_void|barrier|air)$/;
const FLOOR_REACH = 1_000_000;
const FLOOR: Box = {
  min: [-FLOOR_REACH, -1, -FLOOR_REACH],
  max: [FLOOR_REACH, 0, FLOOR_REACH],
};
const WHOLE_BLOCK: Box = { min: [0, 0, 0], max: [1, 1, 1] };
type Rgb = [number, number, number];
const FLOOR_LINE: Record<"dark" | "light", Rgb> = {
  dark: [0.28, 0.28, 0.32],
  light: [0.76, 0.76, 0.79],
};
const BACKDROP: Record<"dark" | "light", Rgb> = {
  dark: [15 / 255, 15 / 255, 19 / 255],
  light: [244 / 255, 244 / 255, 246 / 255],
};
const PICK_REACH = 1000;
const FLOOR_MARGIN = 32;
const DRY = 0;
const WET = 1;
const SOAKED = 2;
const WATER_TEXTURES = [
  "minecraft:block/water_still",
  "minecraft:block/water_flow",
];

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

async function atlasOf(key: string): Promise<ImageData> {
  const image = await createImageBitmap(
    new Blob([await atlasBytes(key)], { type: "image/png" }),
  );
  try {
    const canvas = document.createElement("canvas");
    canvas.width = image.width;
    canvas.height = image.height;
    const context = canvas.getContext("2d");
    if (!context) throw new Error("no 2d context for the texture atlas");
    context.drawImage(image, 0, 0);
    return context.getImageData(0, 0, canvas.width, canvas.height);
  } finally {
    image.close();
  }
}

function resourcesOf(
  view: SchematicView,
  atlas: ImageData,
  meshData: ArrayBuffer | null,
): MeshResources {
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
  const meshes = meshPieces(view.meshes, meshData);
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
    getMeshModel: (id) => meshes.get(id),
  };
}

function nextFrame(): Promise<void> {
  return new Promise((resolve) => requestAnimationFrame(() => resolve()));
}

function floorMesh(
  gl: WebGLRenderingContext,
  mesh: Mesh,
  width: number,
  length: number,
  line: Rgb,
): Mesh {
  mesh.clear();
  const margin = Math.max(FLOOR_MARGIN, Math.max(width, length));
  for (let x = -margin; x <= width + margin; x++) {
    mesh.addLine(x, 0, -margin, x, 0, length + margin, line);
  }
  for (let z = -margin; z <= length + margin; z++) {
    mesh.addLine(-margin, 0, z, width + margin, 0, z, line);
  }
  return mesh.rebuild(gl, { pos: true, color: true });
}

function insideBlock({ min, max }: Box): Box | null {
  const low = min.map((value) => Math.max(0, value)) as Box["min"];
  const high = max.map((value) => Math.min(1, value)) as Box["max"];
  const thin = [0, 1, 2].some((axis) => high[axis] - low[axis] < 1 / 32);
  return thin ? null : { min: low, max: high };
}

function elementBox(from: number[], to: number[], transform: mat4): Box | null {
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

function blockShapes(
  block: SchematicView["palette"][number],
  resources: Resources,
): Box[] {
  if (isCopycat(block)) return copycatBoxes(block, resources);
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
    const transform = variantTransform(variant.x ?? 0, variant.y ?? 0);
    for (const element of elements) {
      const box = elementBox(element.from, element.to, transform);
      if (box) boxes.push(box);
    }
  }
  for (const part of block.parts) {
    const model = resources.getBlockModel(Identifier.parse(part.model));
    const elements = (model as ModelElements | null)?.elements;
    if (!elements) continue;
    described = true;
    const transform = new Float32Array(part.transform) as mat4;
    for (const element of elements) {
      const box = elementBox(element.from, element.to, transform);
      const inside = box && insideBlock(box);
      if (inside) boxes.push(inside);
    }
  }
  return described ? boxes : [WHOLE_BLOCK];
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
  let theme: "dark" | "light" = "dark";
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
    setDark(dark) {
      const next = dark ? "dark" : "light";
      if (next === theme || disposed) return;
      theme = next;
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
