import { getMeshBytes, type SchematicView } from "../schematics";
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
  builtAt,
  steppedLayers,
  sunAt,
  timelineOf,
  type AnimationKind,
  type Standing,
  type Timeline,
} from "./animation";
import {
  boundsOf,
  centerOf,
  farOf,
  fitCamera,
  viewMatrix,
  type Camera,
  type Pick,
  type Ray,
} from "./camera";
import { installCopycats } from "./copycats";
import {
  animatedBlocks,
  arrangeBy,
  CHUNK,
  gridsOf,
  listingOf,
  paletteLook,
  pickedBlock,
  solidsOf,
  type Chunk,
  type Grid,
} from "./grids";
import { NO_HIGHLIGHT, type PartLighting } from "./lighting";
import { loadAtlas, resourcesOf } from "./materials";
import { installParts, shiftOf, swapTextures, textureSwaps } from "./parts";
import { blockShapes } from "./shapes";
import { BACKDROP, FLOOR_LINE, floorMesh, SceneRenderer } from "./stage";
import type { Box } from "./vectors";
import type { Solids } from "./walking";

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
  animate: (kind: AnimationKind, progress: number) => Promise<void>;
  settle: () => Promise<void>;
  standingOf: (kind: AnimationKind, progress: number) => Standing | null;
  layerStep: (
    kind: AnimationKind,
    progress: number,
    by: number,
  ) => number | null;
  duration: (kind: AnimationKind) => number;
  setLit: (lit: boolean) => void;
  setLook: (look: Look) => void;
  solids: Solids;
  dispose: () => void;
}

const FRAME_BUDGET_MS = 8;
const EVERY_FACE_BUDGET_BYTES = 128 * 1024 * 1024;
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
    loadAtlas(view.atlas),
    view.meshData ? getMeshBytes(view.meshData).catch(() => null) : null,
  ]);
  const look = paletteLook(view);
  const { materials, listed, materialOf } = listingOf(view.palette);
  const grids = gridsOf(view, look);
  const [main] = grids;
  const [width, , length] = view.size;
  const animated = animatedBlocks(grids, materialOf);
  const chunks = grids.flatMap((grid) => grid.chunks);
  const extent = boundsOf(view);
  const center = centerOf(extent);
  // The frames between these steps keep a large schematic from freezing the window.
  await nextFrame();
  const resources = resourcesOf(view, atlas, meshData);
  const swaps = view.palette.map((block) =>
    textureSwaps(block.swappedTextures, resources),
  );
  const shifts = view.palette.map(shiftOf);
  await nextFrame();
  let everyFace = false;
  let order: AnimationKind | null = null;
  let timeline: Timeline = timelineOf([], new Float32Array());
  let shownUpTo = ALL_SHOWN.build;
  const shape = shapeOf(animated);
  const topLayer = animated.reduce(
    (top, block) => Math.max(top, block.y + 1),
    0,
  );
  const tiles = WATER_TEXTURES.flatMap((id) => {
    const tile = view.textures[id];
    return tile ? [tile] : [];
  });

  function arrange(kind: AnimationKind): Timeline {
    if (order === kind) return timeline;
    order = kind;
    const times = appearTimes(kind, animated, view.size);
    arrangeBy(grids, times);
    for (const grid of grids) {
      if (grid.appear) renderer.setAppear(grid.appear, grid.index);
    }
    timeline = timelineOf(animated, times);
    return timeline;
  }

  function lightingOf(grid: Grid): PartLighting {
    return {
      opaqueAt: grid.opaqueAt,
      paletteAt: grid.paletteAt,
      stateOf: (palette) => look.states[palette],
      materialOf: (palette) => materialOf[palette],
      adjust: (mesh, palette) => {
        const swapped = swaps[palette];
        if (swapped.length > 0) swapTextures(mesh, swapped);
        const shift = shifts[palette];
        if (shift) mesh.transform(shift);
      },
      water: { wetAt: grid.wetAt, soakedAt: grid.soakedAt, tiles },
      cellOf: grid.keyOf,
    };
  }

  const shapes = new Map<number, Box[]>();

  function shapesOf(index: number): Box[] {
    const known = shapes.get(index);
    if (known) return known;
    const found = blockShapes(view.palette[index], resources);
    shapes.set(index, found);
    return found;
  }

  const solids: Solids = solidsOf(main, shapesOf, () => shownUpTo);
  const renderer = new SceneRenderer(
    gl,
    main.structure,
    resources,
    { chunkSize: CHUNK, useInvisibleBlockBuffer: false },
    extent,
  );
  for (const grid of grids) {
    renderer.addPart(
      grid.size,
      lightingOf(grid),
      grid.placement,
      grid.chunks.map((chunk) => chunk.pos),
    );
  }
  let theme: Look = "dark";
  const floor = floorMesh(gl, renderer.floor, width, length, FLOOR_LINE[theme]);
  let disposed = false;
  const queue = new Set<Chunk>();
  let worker: Promise<void> | null = null;

  async function work() {
    while (queue.size > 0 && !disposed) {
      const started = performance.now();
      for (const chunk of queue) {
        queue.delete(chunk);
        if (renderer.hasChunk(chunk.grid, chunk.slot, everyFace)) continue;
        renderer.buildChunk(chunk.grid, chunk.slot, chunk.blocks, everyFace);
        if (performance.now() - started >= FRAME_BUDGET_MS) break;
      }
      onBuilt?.();
      if (queue.size > 0) await nextFrame();
    }
  }

  function build(): Promise<void> {
    for (const chunk of chunks) {
      if (!renderer.hasChunk(chunk.grid, chunk.slot, everyFace)) {
        queue.add(chunk);
      }
    }
    if (!worker) {
      worker = work().finally(() => {
        worker = null;
      });
    }
    return worker;
  }

  await nextFrame();
  return {
    built: build(),
    draw(camera, drawWidth, drawHeight, withFloor = false, opaque = false) {
      if (disposed) return;
      renderer.aspect = drawWidth / Math.max(1, drawHeight);
      renderer.far = farOf(camera);
      renderer.setViewport(0, 0, drawWidth, drawHeight);
      if (opaque) gl.clearColor(...BACKDROP[theme], 1);
      else gl.clearColor(0, 0, 0, 0);
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      const view = viewMatrix(camera, center);
      if (withFloor) renderer.drawGrid(view);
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
      if (hiding && !everyFace) {
        everyFace = true;
        renderer.showEveryFace(true);
        return build();
      }
      return worker ?? Promise.resolve();
    },
    settle() {
      if (!everyFace || shownUpTo < 1) {
        return worker ?? Promise.resolve();
      }
      everyFace = false;
      renderer.showEveryFace(false);
      return build().then(() => {
        if (!everyFace && !disposed) {
          renderer.trimEveryFace(EVERY_FACE_BUDGET_BYTES);
        }
      });
    },
    duration(kind) {
      return durationOf(kind, shape);
    },
    standingOf(kind, progress) {
      if (!isBuilding(kind)) return null;
      const { built, layer } = builtAt(
        arrange(kind),
        frameOf(kind, progress).build,
      );
      return { built, total: animated.length, layer, layers: topLayer };
    },
    layerStep(kind, progress, by) {
      if (!isLayered(kind)) return null;
      const steps = arrange(kind);
      const { layer } = builtAt(steps, frameOf(kind, progress).build);
      const cut = layerCut(steps, steppedLayers(steps, layer, by));
      return kind === "apart" ? 1 - cut : cut;
    },
    setLit(lit) {
      renderer.lit = lit;
    },
    pick(ray) {
      const picked = pickedBlock(grids, ray, shapesOf, shownUpTo);
      if (!picked) return null;
      return {
        pos: picked.pos,
        name: view.palette[picked.palette].name,
        listedAs: listed[picked.palette],
      };
    },
    setHighlight(name) {
      const at = name === null ? -1 : materials.indexOf(name);
      renderer.highlight = at < 0 ? NO_HIGHLIGHT : at;
    },
    setLook(next) {
      if (next === theme || disposed) return;
      theme = next;
      floorMesh(gl, floor, width, length, FLOOR_LINE[theme]);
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
