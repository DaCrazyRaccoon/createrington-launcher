import { mat4 } from "gl-matrix";
import { Direction, type BlockPos } from "deepslate/core";
import {
  BlockColors,
  BlockModel,
  type Cull,
  type Mesh,
  type Quad,
  type Resources,
} from "deepslate/render";
import type { OpaqueAt, Water, WetAt } from "./types";

const WATER_SURFACE = 14.2;
const WATER_INSET = 0.25;
const WATER_SCALE = mat4.fromScaling(mat4.create(), [1 / 16, 1 / 16, 1 / 16]);

/** The water of a waterlogged block in block units: a face toward water or a full block is left out, and every face left is drawn a little inside the block, so the block's own faces hide it where they cover it. */
export function soakedWater(
  [x, y, z]: BlockPos,
  resources: Resources,
  wetAt: WetAt,
  opaqueAt: OpaqueAt,
): Mesh {
  const covered = (dx: number, dy: number, dz: number) =>
    wetAt(x + dx, y + dy, z + dz) || opaqueAt(x + dx, y + dy, z + dz);
  const cull: Cull = {
    up: wetAt(x, y + 1, z),
    down: covered(0, -1, 0),
    north: covered(0, 0, -1),
    south: covered(0, 0, 1),
    west: covered(-1, 0, 0),
    east: covered(1, 0, 0),
  };
  const low = (culled: boolean | undefined) => (culled ? 0 : WATER_INSET);
  const high = (culled: boolean | undefined) =>
    culled ? 16 : 16 - WATER_INSET;
  const side = (cullface: Direction) => ({
    texture: "#flow",
    tintindex: 0,
    cullface,
  });
  const model = new BlockModel(
    undefined,
    { still: "block/water_still", flow: "block/water_flow" },
    [
      {
        from: [low(cull.west), low(cull.down), low(cull.north)],
        to: [high(cull.east), cull.up ? 16 : WATER_SURFACE, high(cull.south)],
        faces: {
          up: { texture: "#still", tintindex: 0, cullface: Direction.UP },
          down: { texture: "#still", tintindex: 0, cullface: Direction.DOWN },
          north: side(Direction.NORTH),
          east: side(Direction.EAST),
          south: side(Direction.SOUTH),
          west: side(Direction.WEST),
        },
      },
    ],
  );
  return model
    .getMesh(resources, cull, BlockColors.water({}))
    .transform(WATER_SCALE);
}

export function takeWater(mesh: Mesh, tiles: Water["tiles"]): Quad[] {
  const wet: Quad[] = [];
  const dry: Quad[] = [];
  for (const quad of mesh.quads) {
    const one = quad.v1.texture;
    const other = quad.v3.texture;
    const u = one && other ? (one[0] + other[0]) / 2 : NaN;
    const v = one && other ? (one[1] + other[1]) / 2 : NaN;
    const water = tiles.some(
      ([u0, v0, u1, v1]) => u > u0 && u < u1 && v > v0 && v < v1,
    );
    (water ? wet : dry).push(quad);
  }
  mesh.quads = dry;
  return wet;
}
