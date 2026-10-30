import { mat4, type vec3 } from "gl-matrix";
import { BlockState, Identifier, type BlockPos } from "deepslate/core";
import type { NbtCompound } from "deepslate/nbt";
import {
  BlockDefinition,
  BlockModel,
  StructureRenderer,
  type Resources,
} from "deepslate/render";
import { copycatTag, installCopycats } from "./copycats";
import type { SchematicView } from "./schematics";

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

export interface Scene {
  built: Promise<void>;
  draw: (camera: Camera, width: number, height: number) => void;
  showLayers: (top: number) => Promise<void>;
  dispose: () => void;
}

interface Placed {
  pos: BlockPos;
  state: BlockState;
  nbt?: NbtCompound;
}

const FIELD_OF_VIEW = (70 * Math.PI) / 180;
const NEAR = 0.1;
const MIN_FAR = 500;
const CHUNK = 16;
const FRAME_BUDGET_MS = 12;
const TRANSLUCENT_COPYCAT = "/translucent";
const START_YAW = 0.75;
const START_PITCH = 0.5;
const FIT = 0.72;

class SceneRenderer extends StructureRenderer {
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
  const [width, height, length] = view.size;
  const keyOf = (x: number, y: number, z: number) =>
    (x * height + y) * length + z;
  const all: Placed[] = [];
  const byKey = new Map<number, Placed>();
  for (let at = 0; at + 3 < view.blocks.length; at += 4) {
    const [x, y, z, state] = view.blocks.slice(at, at + 4);
    const placed: Placed = {
      pos: [x, y, z],
      state: states[state],
      nbt: tags[state],
    };
    all.push(placed);
    byKey.set(keyOf(x, y, z), placed);
  }
  const center = centerOf(boundsOf(view));
  let top = height;
  let live = false;
  let shown: Placed[] = all;
  const structure = {
    getSize: (): BlockPos => [width, height, length],
    getBlocks: () => (live ? shown : []),
    getBlock: (pos: BlockPos) => {
      const [x, y, z] = pos;
      if (x < 0 || y < 0 || z < 0 || x >= width || y >= top || z >= length) {
        return null;
      }
      return byKey.get(keyOf(x, y, z)) ?? null;
    },
  };
  const renderer = new SceneRenderer(gl, structure, resourcesOf(view, atlas), {
    chunkSize: CHUNK,
    useInvisibleBlockBuffer: false,
  });
  const chunks: vec3[] = [];
  for (let x = 0; x < Math.ceil(width / CHUNK); x++) {
    for (let y = 0; y < Math.ceil(height / CHUNK); y++) {
      for (let z = 0; z < Math.ceil(length / CHUNK); z++)
        chunks.push([x, y, z]);
    }
  }
  let disposed = false;
  let building = 0;

  async function build() {
    const run = ++building;
    live = true;
    let at = 0;
    while (at < chunks.length) {
      const started = performance.now();
      while (
        at < chunks.length &&
        performance.now() - started < FRAME_BUDGET_MS
      ) {
        renderer.updateStructureBuffers([chunks[at]]);
        at++;
      }
      onBuilt?.();
      if (at < chunks.length) await nextFrame();
      if (disposed || run !== building) return;
    }
  }

  return {
    built: build(),
    draw(camera, drawWidth, drawHeight) {
      if (disposed) return;
      renderer.aspect = drawWidth / Math.max(1, drawHeight);
      renderer.far = farOf(camera);
      renderer.setViewport(0, 0, drawWidth, drawHeight);
      gl.clearColor(0, 0, 0, 0);
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      renderer.drawStructure(viewMatrix(camera, center));
    },
    showLayers(layers) {
      top = Math.max(1, Math.min(height, layers));
      shown = top >= height ? all : all.filter((placed) => placed.pos[1] < top);
      return build();
    },
    dispose() {
      disposed = true;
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
