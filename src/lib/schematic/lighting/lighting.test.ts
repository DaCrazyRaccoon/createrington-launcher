import { describe, expect, it, vi } from "vitest";
import { vec3 } from "gl-matrix";
import { BlockState, type BlockPos } from "deepslate/core";
import { Vector } from "deepslate/math";
import {
  BlockDefinition,
  BlockModel,
  Mesh,
  Quad,
  type Resources,
} from "deepslate/render";
import {
  ChunkMesher,
  SUN,
  daylight,
  occludeMesh,
  shadowMapSize,
  soakedWater,
  sunFrame,
  type Extent,
  type MeshedBlock,
  type OpaqueAt,
  type PartLighting,
  type Water,
} from ".";
import { logError } from "../../uiLog";
import { FastMesh, type Packed } from "./mesh";

vi.mock("../../uiLog", () => ({ logError: vi.fn() }));

function face(points: [number, number, number][]): Quad {
  const [a, b, c, d] = points.map(([x, y, z]) => new Vector(x, y, z));
  const quad = Quad.fromPoints(a, b, c, d);
  const normal = quad.normal();
  quad.forEach((vertex) => (vertex.normal = normal));
  return quad;
}

function topFace(y: number): Quad {
  return face([
    [0, y, 0],
    [0, y, 1],
    [1, y, 1],
    [1, y, 0],
  ]);
}

function shades(quad: Quad): number[] {
  return quad.vertices().map((vertex) => vertex.normal?.length() ?? NaN);
}

function solidAt(...blocks: [number, number, number][]): OpaqueAt {
  const set = new Set(blocks.map((block) => block.join(",")));
  return (x, y, z) => set.has(`${x},${y},${z}`);
}

describe("occludeMesh", () => {
  it("leaves a face in the open at full brightness", () => {
    const quad = topFace(1);
    occludeMesh(new Mesh([quad]), [0, 0, 0], () => false);
    expect(shades(quad)).toEqual([1, 1, 1, 1]);
  });

  it("darkens the corners next to a block beside the face", () => {
    const quad = topFace(1);
    occludeMesh(new Mesh([quad]), [0, 0, 0], solidAt([1, 1, 0]));
    const [west0, west1, east1, east0] = shades(quad);
    expect(west0).toBe(1);
    expect(west1).toBe(1);
    expect(east1).toBeCloseTo(0.8);
    expect(east0).toBeCloseTo(0.8);
  });

  it("treats a corner walled on both sides as blocked and lands at 0.4", () => {
    const quad = topFace(1);
    occludeMesh(new Mesh([quad]), [0, 0, 0], solidAt([1, 1, 0], [0, 1, -1]));
    const [, , , east0] = shades(quad);
    expect(east0).toBeCloseTo(0.4);
  });

  it("reads the block's own row for a face that is not on its boundary", () => {
    const slabTop = topFace(0.5);
    occludeMesh(new Mesh([slabTop]), [0, 0, 0], solidAt([1, 0, 0]));
    const [west0, , east1] = shades(slabTop);
    expect(west0).toBe(1);
    expect(east1).toBeCloseTo(0.8);
  });

  it("leaves a quad that is not axis aligned alone", () => {
    const diagonal = face([
      [0, 0, 0],
      [0, 1, 0],
      [1, 1, 1],
      [1, 0, 1],
    ]);
    occludeMesh(new Mesh([diagonal]), [0, 0, 0], () => true);
    expect(shades(diagonal).every((shade) => Math.abs(shade - 1) < 1e-9)).toBe(
      true,
    );
  });

  it("keeps the normal's direction", () => {
    const quad = topFace(1);
    occludeMesh(new Mesh([quad]), [0, 0, 0], solidAt([1, 1, 0]));
    for (const vertex of quad.vertices()) {
      const normal = vertex.normal?.normalize().components() ?? [];
      expect(normal[1]).toBeCloseTo(1);
    }
  });
});

const ATLAS = {
  getTextureUV: () => [0, 0, 1, 1],
  getPixelSize: () => 1 / 16,
} as unknown as Resources;

function bounds(mesh: Mesh): { low: number[]; high: number[] } {
  const points = mesh.quads.flatMap((quad) =>
    quad.vertices().map((vertex) => vertex.pos.components()),
  );
  return {
    low: [0, 1, 2].map((axis) => Math.min(...points.map((p) => p[axis]))),
    high: [0, 1, 2].map((axis) => Math.max(...points.map((p) => p[axis]))),
  };
}

describe("soakedWater", () => {
  const dry = () => false;

  it("draws all six faces a little inside the block, the top below it", () => {
    const water = soakedWater([4, 2, 7], ATLAS, dry, dry);
    expect(water.quads).toHaveLength(6);
    const { low, high } = bounds(water);
    for (const axis of [0, 1, 2]) {
      expect(low[axis]).toBeGreaterThan(0);
      expect(low[axis]).toBeLessThan(1 / 32);
    }
    expect(high[0]).toBeGreaterThan(1 - 1 / 32);
    expect(high[0]).toBeLessThan(1);
    expect(high[1]).toBeCloseTo(14.2 / 16);
  });

  it("leaves out the faces toward water and full blocks and reaches them", () => {
    const water = soakedWater(
      [4, 2, 7],
      ATLAS,
      solidAt([4, 3, 7], [5, 2, 7]),
      solidAt([4, 1, 7]),
    );
    expect(water.quads).toHaveLength(3);
    const { low, high } = bounds(water);
    expect(high[1]).toBe(1);
    expect(low[1]).toBe(0);
    expect(high[0]).toBe(1);
    expect(low[0]).toBeGreaterThan(0);
  });
});

const WATER_TILE: [number, number, number, number] = [0, 0, 0.5, 0.5];
const STONE_TILE: [number, number, number, number] = [0.5, 0.5, 1, 1];
const STONE = "test:stone";
const SLAB = "test:slab";
const STAIRS = "test:stairs";
const KELP = "minecraft:kelp";
const SIDES = ["up", "down", "north", "south", "east", "west"];

function boxModel(height: number, culled: boolean): BlockModel {
  const faces = Object.fromEntries(
    SIDES.map((side) => [
      side,
      culled && (side !== "up" || height === 16)
        ? { texture: "#all", cullface: side }
        : { texture: "#all" },
    ]),
  );
  return BlockModel.fromJson({
    textures: { all: "test:block/stone" },
    elements: [{ from: [0, 0, 0], to: [16, height, 16], faces }],
  });
}

const MODELS: Record<string, BlockModel> = {
  [STONE]: boxModel(16, true),
  [SLAB]: boxModel(8, true),
  [STAIRS]: boxModel(16, true),
  [KELP]: boxModel(16, false),
};

const BLOCKS = {
  getTextureUV: (id: { path: string }) =>
    id.path.startsWith("block/water") ? WATER_TILE : STONE_TILE,
  getPixelSize: () => 1 / 32,
  getBlockDefinition: (id: { toString(): string }) =>
    id.toString() in MODELS
      ? BlockDefinition.fromJson({ variants: { "": { model: id.toString() } } })
      : null,
  getBlockModel: (id: { toString(): string }) => MODELS[id.toString()] ?? null,
  getBlockFlags: (id: { toString(): string }) => ({
    opaque: id.toString() === STONE,
  }),
  getBlockProperties: () => null,
  getDefaultBlockProperties: () => null,
} as unknown as Resources;

interface Put {
  pos: BlockPos;
  name: string;
  properties?: Record<string, string>;
}

function meshing(puts: Put[], water?: Water, adjust?: PartLighting["adjust"]) {
  const states = puts.map(
    (put) => new BlockState(put.name, put.properties ?? {}),
  );
  const blocks: MeshedBlock[] = puts.map((put, palette) => ({
    pos: put.pos,
    state: states[palette],
    palette,
  }));
  const placed = new Map(puts.map((put, at) => [put.pos.join(","), at]));
  const paletteAt = (x: number, y: number, z: number) =>
    placed.get(`${x},${y},${z}`) ?? -1;
  const mesher = new ChunkMesher(BLOCKS, {
    opaqueAt: (x, y, z) => puts[paletteAt(x, y, z)]?.name === STONE,
    paletteAt,
    stateOf: (palette) => states[palette],
    materialOf: (palette) => palette + 10,
    cellOf: (x, y, z) => x * 100 + y * 10 + z,
    water,
    adjust,
  });
  return { mesher, blocks };
}

interface Kept {
  count: number;
  pos: number[];
  color: number[];
  texture: number[];
  limit: number[];
  normal: number[];
  material: number[];
  cell: number[];
}

function kept(packed: Packed): Kept {
  const { count } = packed;
  return {
    count,
    pos: Array.from(packed.pos.subarray(0, count * 12)),
    color: Array.from(packed.color.subarray(0, count * 12)),
    texture: Array.from(packed.texture.subarray(0, count * 8)),
    limit: Array.from(packed.limit.subarray(0, count * 16)),
    normal: Array.from(packed.normal.subarray(0, count * 12)),
    material: Array.from(packed.material.subarray(0, count)),
    cell: Array.from(packed.cell.subarray(0, count)),
  };
}

function facing(packed: Packed, [x, y, z]: [number, number, number]): number {
  let found = 0;
  for (let quad = 0; quad < packed.count; quad++) {
    const at = quad * 12;
    const length = Math.hypot(
      packed.normal[at],
      packed.normal[at + 1],
      packed.normal[at + 2],
    );
    const toward =
      (packed.normal[at] * x +
        packed.normal[at + 1] * y +
        packed.normal[at + 2] * z) /
      length;
    if (toward > 0.99) found++;
  }
  return found;
}

function waterQuads(packed: Packed): number {
  let found = 0;
  for (let quad = 0; quad < packed.count; quad++) {
    const at = quad * 8;
    const u = (packed.texture[at] + packed.texture[at + 4]) / 2;
    const v = (packed.texture[at + 1] + packed.texture[at + 5]) / 2;
    if (u < 0.5 && v < 0.5) found++;
  }
  return found;
}

describe("ChunkMesher", () => {
  const stairsAt: [number, number, number][] = [
    [4, 2, 7],
    [5, 2, 7],
  ];
  const soaking: Water = {
    wetAt: solidAt(...stairsAt),
    soakedAt: solidAt(...stairsAt),
    tiles: [WATER_TILE],
  };
  const flooded: Put[] = [
    { pos: [4, 2, 7], name: STAIRS, properties: { waterlogged: "true" } },
    { pos: [5, 2, 7], name: STAIRS, properties: { waterlogged: "true" } },
    { pos: [4, 1, 7], name: STONE },
  ];

  it("culls a waterlogged block's own faces only toward full blocks", () => {
    const { mesher, blocks } = meshing(flooded, soaking);
    const { opaque } = mesher.mesh([blocks[0]], false);
    expect(opaque.count).toBe(5);
    expect(facing(opaque, [1, 0, 0])).toBe(1);
    expect(facing(opaque, [0, -1, 0])).toBe(0);
  });

  it("leaves out a block that cannot be meshed and writes why into the log", () => {
    const failure = new Error("no texture");
    const { mesher, blocks } = meshing(
      [{ pos: [0, 0, 0], name: STONE }],
      undefined,
      () => {
        throw failure;
      },
    );

    const { opaque } = mesher.mesh(blocks, false);

    expect(opaque.count).toBe(0);
    expect(logError).toHaveBeenCalledWith(
      "warn",
      "schematic",
      failure,
      expect.stringContaining("Block: test:stone"),
    );
  });

  it("culls a dry block's face toward a full block", () => {
    const { mesher, blocks } = meshing([
      { pos: [0, 0, 0], name: STONE },
      { pos: [1, 0, 0], name: STONE },
    ]);
    const { opaque } = mesher.mesh([blocks[0]], false);
    expect(opaque.count).toBe(5);
    expect(facing(opaque, [1, 0, 0])).toBe(0);
  });

  it("replaces deepslate's water of a waterlogged block and draws it translucent", () => {
    const { mesher, blocks } = meshing(flooded, soaking);
    const { opaque, translucent } = mesher.mesh([blocks[0]], false);
    expect(waterQuads(opaque)).toBe(0);
    expect(translucent.count).toBe(4);
    expect(waterQuads(translucent)).toBe(4);
    const xs = kept(translucent).pos.filter((_, at) => at % 3 === 0);
    expect(Math.min(...xs)).toBeGreaterThan(4);
    expect(Math.max(...xs)).toBe(5);
  });

  it("moves the water of a block that always stands in water, such as kelp", () => {
    const { mesher, blocks } = meshing([{ pos: [9, 2, 7], name: KELP }], {
      wetAt: solidAt([9, 2, 7]),
      soakedAt: () => false,
      tiles: [WATER_TILE],
    });
    const { opaque, translucent } = mesher.mesh(blocks, false);
    expect(opaque.count).toBe(6);
    expect(waterQuads(opaque)).toBe(0);
    expect(translucent.count).toBe(6);
    expect(waterQuads(translucent)).toBe(6);
  });

  const cluster: Put[] = [
    { pos: [1, 1, 1], name: STONE },
    { pos: [2, 1, 1], name: STONE },
    { pos: [1, 2, 1], name: STONE },
    { pos: [2, 2, 2], name: STONE },
    { pos: [1, 1, 2], name: SLAB },
    { pos: [3, 1, 1], name: SLAB },
    { pos: [40, 7, 113], name: STONE },
    { pos: [40, 7, 114], name: SLAB },
  ];

  it.each([false, true])(
    "places a block it has drawn before exactly as one built on its own (every face: %s)",
    (everyFace) => {
      const cached = meshing(cluster);
      const built = meshing(cluster, {
        wetAt: () => true,
        soakedAt: () => false,
        tiles: [],
      });
      const one = kept(cached.mesher.mesh(cached.blocks, everyFace).opaque);
      const other = kept(built.mesher.mesh(built.blocks, everyFace).opaque);
      expect(one.count).toBeGreaterThan(20);
      expect(one).toEqual(other);
    },
  );

  it("keeps every face and leaves the shading out when asked to", () => {
    const { mesher, blocks } = meshing([
      { pos: [1, 1, 1], name: STONE },
      { pos: [2, 1, 1], name: STONE },
      { pos: [0, 1, 1], name: STONE },
      { pos: [1, 2, 1], name: STONE },
      { pos: [1, 0, 1], name: STONE },
      { pos: [1, 1, 2], name: STONE },
      { pos: [1, 1, 0], name: STONE },
    ]);
    expect(mesher.mesh([blocks[0]], false).opaque.count).toBe(0);
    const whole = kept(mesher.mesh([blocks[0]], true).opaque);
    expect(whole.count).toBe(6);
    for (let at = 0; at < whole.normal.length; at += 3) {
      expect(Math.hypot(...whole.normal.slice(at, at + 3))).toBeCloseTo(1);
    }
  });

  it("darkens the corners of a face next to a block beside it", () => {
    const { mesher, blocks } = meshing([
      { pos: [0, 0, 0], name: STONE },
      { pos: [1, 1, 0], name: STONE },
    ]);
    const { normal, count } = kept(mesher.mesh([blocks[0]], false).opaque);
    const tops: number[] = [];
    for (let quad = 0; quad < count; quad++) {
      for (let corner = 0; corner < 4; corner++) {
        const at = (quad * 4 + corner) * 3;
        if (normal[at + 1] > 0.5) tops.push(normal[at + 1]);
      }
    }
    expect(tops.sort()).toEqual([
      expect.closeTo(0.8),
      expect.closeTo(0.8),
      expect.closeTo(1),
      expect.closeTo(1),
    ]);
  });

  it("writes the block's material and cell on each of its quads", () => {
    const { mesher, blocks } = meshing([
      { pos: [9, 9, 9], name: STONE },
      { pos: [1, 2, 3], name: SLAB },
    ]);
    const { material, cell } = kept(mesher.mesh(blocks, false).opaque);
    expect(material).toEqual([...Array(6).fill(10), ...Array(6).fill(11)]);
    expect(cell).toEqual([...Array(6).fill(999), ...Array(6).fill(123)]);
  });
});

function recordingGl() {
  const uploads: number[][] = [];
  const deleted: unknown[] = [];
  const gl = {
    ARRAY_BUFFER: 1,
    STATIC_DRAW: 2,
    createBuffer: () => ({}),
    bindBuffer: () => undefined,
    bufferData: (_target: number, data: Float32Array) => {
      uploads.push(Array.from(data));
    },
    deleteBuffer: (buffer: unknown) => {
      deleted.push(buffer);
    },
  } as unknown as WebGLRenderingContext;
  return { gl, uploads, deleted };
}

describe("FastMesh", () => {
  const { mesher, blocks } = meshing([{ pos: [1, 2, 3], name: STONE }]);
  const INDICES = {} as WebGLBuffer;

  it("draws the quads it was filled with without keeping them", () => {
    const { gl, uploads } = recordingGl();
    const mesh = new FastMesh();
    expect(mesh.isEmpty()).toBe(true);
    mesh.fill(gl, mesher.mesh(blocks, false).opaque, 2, 5, INDICES);
    expect(mesh.isEmpty()).toBe(false);
    expect(mesh.quadVertices()).toBe(12);
    expect(mesh.quadIndices()).toBe(18);
    expect(mesh.quads).toHaveLength(0);
    expect(mesh.indexBuffer).toBe(INDICES);
    expect(uploads.map((data) => data.length)).toEqual([
      36, 36, 24, 48, 36, 36,
    ]);
  });

  it("writes when each block appears and writes it again for another order", () => {
    const { gl, uploads } = recordingGl();
    const mesh = new FastMesh();
    mesh.appear = new Float32Array(200);
    mesh.appear[123] = 0.25;
    mesh.fill(gl, mesher.mesh(blocks, false).opaque, 0, 1, INDICES);
    expect(uploads[uploads.length - 1]).toEqual([
      10, 123, 0.25, 10, 123, 0.25, 10, 123, 0.25, 10, 123, 0.25,
    ]);
    mesh.appear = new Float32Array(200).fill(0.5);
    mesh.refreshAppear(gl);
    expect(uploads[uploads.length - 1]).toEqual([
      10, 123, 0.5, 10, 123, 0.5, 10, 123, 0.5, 10, 123, 0.5,
    ]);
  });

  it("gives its buffers back", () => {
    const { gl, deleted } = recordingGl();
    const mesh = new FastMesh();
    mesh.fill(gl, mesher.mesh(blocks, false).opaque, 0, 6, INDICES);
    mesh.free(gl);
    expect(deleted).toHaveLength(6);
    expect(mesh.isEmpty()).toBe(true);
    expect(mesh.bytes()).toBe(0);
  });
});

describe("daylight", () => {
  it("is white with the sun high and warm and dim with the sun low", () => {
    expect(daylight([0, 1, 0])).toEqual({ sun: [1, 1, 1], sky: [1, 1, 1] });
    const dawn = daylight([0.99, 0.02, 0.1]);
    expect(dawn.sun[0]).toBe(1);
    expect(dawn.sun[2]).toBeLessThan(0.5);
    expect(dawn.sky[0]).toBeLessThan(dawn.sky[2]);
  });
});

describe("sunFrame", () => {
  const extent: Extent = { low: [0, 0, 0], high: [20, 8, 12] };

  it("maps every corner of the extent inside the shadow map's clip cube", () => {
    const frame = sunFrame(extent, 1024);
    for (const x of [0, 20]) {
      for (const y of [0, 8]) {
        for (const z of [0, 12]) {
          const clip = vec3.transformMat4(
            vec3.create(),
            [x, y, z],
            frame.matrix,
          );
          for (const part of clip) {
            expect(part).toBeGreaterThan(-1);
            expect(part).toBeLessThan(1);
          }
        }
      }
    }
  });

  it("looks along the sun so a point toward the sun lands nearer", () => {
    const frame = sunFrame(extent, 1024);
    const center: [number, number, number] = [10, 4, 6];
    const nearer = vec3.scaleAndAdd(vec3.create(), center, SUN, 2);
    const depthAt = (point: vec3) =>
      vec3.transformMat4(vec3.create(), point, frame.matrix)[2];
    expect(depthAt(nearer)).toBeLessThan(depthAt(center));
  });

  it("spans the extent with its texels", () => {
    const frame = sunFrame(extent, 1024);
    expect(frame.texel).toBeGreaterThan(0.012);
    expect(frame.texel).toBeLessThan(0.03);
  });
});

describe("shadowMapSize", () => {
  it("gives a small build the smallest map and a big one a bigger power of two", () => {
    expect(shadowMapSize({ low: [0, 0, 0], high: [10, 10, 10] }, 16384)).toBe(
      512,
    );
    expect(shadowMapSize({ low: [0, 0, 0], high: [120, 40, 100] }, 16384)).toBe(
      2048,
    );
  });

  it("never asks for more than the GPU allows", () => {
    expect(shadowMapSize({ low: [0, 0, 0], high: [500, 100, 500] }, 1024)).toBe(
      1024,
    );
  });
});
