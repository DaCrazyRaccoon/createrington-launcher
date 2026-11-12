import { BlockState, Identifier } from "deepslate/core";
import { Mesh } from "deepslate/render";
import { meshBytes, rowOf, type SchematicView } from "../schematics";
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
  isStanding,
  builtAt,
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
import { CHUNK, layOut, type Chunk, type Grid } from "./grids";
import type { PartLighting } from "./lighting";
import { loadAtlas, resourcesOf } from "./materials";
import {
  drawnName,
  installParts,
  partsTag,
  shiftOf,
  swapTextures,
  textureSwaps,
} from "./parts";
import { blockShapes, WHOLE_BLOCK } from "./shapes";
import { BACKDROP, FLOOR_LINE, floorMesh, SceneRenderer } from "./stage";
import { cellAround, placementOf, rayInto } from "./subLevels";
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
const FLOOR_REACH = 1_000_000;
const FLOOR: Box = {
  min: [-FLOOR_REACH, -1, -FLOOR_REACH],
  max: [FLOOR_REACH, 0, FLOOR_REACH],
};
const PICK_REACH = 1000;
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
    view.meshData ? meshBytes(view.meshData).catch(() => null) : null,
  ]);
  const translucent = new Set(view.translucent);
  const states = view.palette.map(
    (block) =>
      new BlockState(
        Identifier.parse(
          drawnName(block, copycatStateName(block, translucent)),
        ),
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
  const look = { states, tags, hides, wet, soaked };
  const [width, height, length] = view.size;
  const listed = view.palette.map(rowOf);
  const materials = [...new Set(listed)];
  const materialOf = listed.map((material) => materials.indexOf(material));
  const main = layOut(0, view.size, view.blocks, null, look);
  const grids: Grid[] = [
    main,
    ...view.subLevels.map((part, at) =>
      layOut(at + 1, part.size, part.blocks, placementOf(part), look),
    ),
  ];
  const animated: AnimatedBlock[] = grids.flatMap((grid) =>
    grid.blocks.map(({ pos, palette }) => {
      const [x, y, z] = grid.placement ? cellAround(pos, grid.placement) : pos;
      return { x, y, z, material: materialOf[palette] };
    }),
  );
  const chunks = grids.flatMap((grid) => grid.chunks);
  const extent = boundsOf(view);
  const center = centerOf(extent);
  await nextFrame();
  const resources = resourcesOf(view, atlas, meshData);
  const swaps = view.palette.map((block) =>
    textureSwaps(block.swappedTextures, resources),
  );
  const shifts = view.palette.map(shiftOf);
  await nextFrame();
  let keepingEveryFace = false;
  let order: AnimationKind | null = null;
  let timeline: Timeline = timelineOf([], new Float32Array());
  let shownUpTo = ALL_SHOWN.build;
  const shape = shapeOf(animated);
  const topLayer = animated.reduce(
    (top, block) => Math.max(top, block.y + 1),
    0,
  );
  const isStandingAt = (grid: Grid, key: number) =>
    grid.appear === null || isStanding(grid.appear[key], shownUpTo);

  function arrange(kind: AnimationKind): Timeline {
    if (order === kind) return timeline;
    order = kind;
    const times = appearTimes(kind, animated, view.size);
    let first = 0;
    for (const grid of grids) {
      const [across, up, along] = grid.size;
      const byCell = new Float32Array(across * up * along);
      grid.cells.forEach((cell, at) => {
        byCell[cell] = times[first + at];
      });
      first += grid.cells.length;
      grid.appear = byCell;
      renderer.setAppear(byCell, grid.index);
    }
    timeline = timelineOf(animated, times);
    return timeline;
  }

  function lightingOf(grid: Grid): PartLighting {
    return {
      opaqueAt: grid.opaqueAt,
      materialAt: (x, y, z) => {
        const placed = grid.byKey.get(grid.keyOf(x, y, z));
        return placed ? materialOf[placed.palette] : -1;
      },
      adjust: (mesh, pos) => {
        const placed = grid.byKey.get(grid.keyOf(pos[0], pos[1], pos[2]));
        if (!placed) return;
        const swapped = swaps[placed.palette];
        if (swapped.length > 0) swapTextures(mesh, swapped);
        const shift = shifts[placed.palette];
        if (shift) mesh.transform(shift);
      },
      water: {
        wetAt: grid.wetAt,
        soakedAt: grid.soakedAt,
        tiles: WATER_TEXTURES.flatMap((id) => {
          const tile = view.textures[id];
          return tile ? [tile] : [];
        }),
      },
      cellOf: grid.keyOf,
      keepsEveryFace: () => keepingEveryFace,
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
          const key = main.keyOf(x, y, z);
          const placed = main.byKey.get(key);
          if (!placed || !isStandingAt(main, key)) continue;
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
  const renderer = new SceneRenderer(
    gl,
    main.structure,
    resources,
    { chunkSize: CHUNK, useInvisibleBlockBuffer: false },
    { extent, ...lightingOf(main) },
  );
  for (const grid of grids) {
    if (grid.placement) {
      renderer.addPart(grid.structure, lightingOf(grid), grid.placement);
    }
    renderer.useFastMeshes(
      grid.chunks.map((chunk) => chunk.pos),
      grid.index,
    );
  }
  let theme: Look = "dark";
  const floor = floorMesh(gl, new Mesh(), width, length, FLOOR_LINE[theme]);
  (renderer as unknown as { gridMesh: Mesh }).gridMesh = floor;
  let disposed = false;
  const queue = new Set<Chunk>();
  let worker: Promise<void> | null = null;

  async function work() {
    while (queue.size > 0 && !disposed) {
      const started = performance.now();
      for (const chunk of queue) {
        queue.delete(chunk);
        const grid = grids[chunk.grid];
        grid.current = chunk;
        renderer.updateStructureBuffers([chunk.pos], grid.index);
        grid.current = null;
        if (performance.now() - started >= FRAME_BUDGET_MS) break;
      }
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
      if (hiding && !keepingEveryFace) {
        keepingEveryFace = true;
        return build(chunks);
      }
      return worker ?? Promise.resolve();
    },
    settle() {
      if (!keepingEveryFace || shownUpTo < 1) {
        return worker ?? Promise.resolve();
      }
      keepingEveryFace = false;
      return build(chunks);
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
      let nearest: { grid: Grid; key: number; distance: number } | null = null;
      for (const grid of grids) {
        const hit = castRay(
          grid.inverse ? rayInto(ray, grid.inverse) : ray,
          grid.size,
          PICK_REACH,
          (x, y, z) => {
            const key = grid.keyOf(x, y, z);
            const placed = grid.byKey.get(key);
            if (!placed || !isStandingAt(grid, key)) return [];
            const boxes = shapesOf(placed.palette);
            return boxes.length > 0 ? boxes : [WHOLE_BLOCK];
          },
        );
        if (hit && (nearest === null || hit.distance < nearest.distance)) {
          nearest = {
            grid,
            key: grid.keyOf(...hit.cell),
            distance: hit.distance,
          };
        }
      }
      const placed = nearest?.grid.byKey.get(nearest.key);
      if (!nearest || !placed) return null;
      const { placement } = nearest.grid;
      return {
        pos: placement ? cellAround(placed.pos, placement) : placed.pos,
        name: view.palette[placed.palette].name,
        listedAs: listed[placed.palette],
      };
    },
    setHighlight(name) {
      renderer.highlight = name === null ? -1 : materials.indexOf(name);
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
