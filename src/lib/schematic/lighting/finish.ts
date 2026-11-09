import { BlockPos, type BlockState, type Direction } from "deepslate/core";
import { Vector } from "deepslate/math";
import type { ChunkBuilder, Mesh, Resources } from "deepslate/render";
import { translucentMeshAt } from "./grid";
import { occludeMesh } from "./smooth";
import type { Lighting } from "./types";
import { soakedWater, takeWater } from "./water";

interface Finishing {
  finishChunkMesh(mesh: Mesh, pos: BlockPos): void;
  needsCull(
    block: { pos: BlockPos; state: BlockState },
    dir: Direction,
  ): boolean;
}

/** Hooks the chunk builder: shading and material per block, and water drawn as water. A waterlogged block's own faces are culled only by full blocks, deepslate's water of it is replaced by `soakedWater`, and every water face moves into the translucent mesh. */
export function finishWith(
  builder: ChunkBuilder,
  resources: Resources,
  { opaqueAt, materialAt, retexture, water, cellOf, loose }: Lighting,
): void {
  const hooked = builder as unknown as Finishing;
  const finish = hooked.finishChunkMesh;
  const needsCull = hooked.needsCull;
  hooked.needsCull = (block, dir) => {
    const soaked = water?.soakedAt(...block.pos) ?? false;
    if (loose?.()) {
      return !soaked && block.state.isWaterlogged()
        ? needsCull.call(builder, block, dir)
        : false;
    }
    return soaked
      ? opaqueAt(...BlockPos.towards(block.pos, dir))
      : needsCull.call(builder, block, dir);
  };
  hooked.finishChunkMesh = (mesh, pos) => {
    retexture?.(mesh, pos);
    const [x, y, z] = pos;
    if (water?.soakedAt(x, y, z)) {
      takeWater(mesh, water.tiles);
      mesh.merge(soakedWater(pos, resources, water.wetAt, opaqueAt));
    }
    finish.call(builder, mesh, pos);
    if (!loose?.()) occludeMesh(mesh, pos, opaqueAt);
    const material = new Vector(materialAt(x, y, z), cellOf?.(x, y, z) ?? 0, 0);
    for (const quad of mesh.quads) {
      quad.forEach((vertex) => (vertex.blockPos = material));
    }
    if (water?.wetAt(x, y, z)) {
      const wet = takeWater(mesh, water.tiles);
      if (wet.length > 0) translucentMeshAt(builder, pos).quads.push(...wet);
    }
  };
}
