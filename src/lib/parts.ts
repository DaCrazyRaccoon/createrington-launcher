import { mat4 } from "gl-matrix";
import { Identifier } from "deepslate/core";
import { Vector } from "deepslate/math";
import type { NbtCompound } from "deepslate/nbt";
import {
  Cull,
  Mesh,
  Quad,
  SpecialRenderers,
  Vertex,
  type Resources,
} from "deepslate/render";
import type { MeshGroup } from "./generated/MeshGroup";
import type { PaletteBlock } from "./generated/PaletteBlock";
import type { Part } from "./generated/Part";

export interface MeshPiece {
  texture: string;
  corners: Float32Array;
}

export interface MeshResources extends Resources {
  getMeshModel: (id: string) => MeshPiece[] | undefined;
}

const WHITE: [number, number, number] = [1, 1, 1];
const CORNER = 5;
const SIXTEENTH = mat4.fromScaling(mat4.create(), [1 / 16, 1 / 16, 1 / 16]);

class PartsTag {
  constructor(readonly parts: Part[]) {}
}

export function partsTag(block: PaletteBlock): NbtCompound | undefined {
  return block.parts.length > 0
    ? (new PartsTag(block.parts) as unknown as NbtCompound)
    : undefined;
}

export function meshPieces(
  meshes: Record<string, MeshGroup[]>,
  data: ArrayBuffer | null,
): Map<string, MeshPiece[]> {
  const numbers = new Float32Array(data ?? new ArrayBuffer(0));
  const pieces = new Map<string, MeshPiece[]>();
  for (const [model, groups] of Object.entries(meshes)) {
    pieces.set(
      model,
      groups.map((group) => ({
        texture: group.texture,
        corners: numbers.subarray(group.start, group.start + group.count),
      })),
    );
  }
  return pieces;
}

const built = new WeakMap<MeshPiece[], Mesh>();

function copyOf(mesh: Mesh): Mesh {
  return new Mesh(
    mesh.quads.map((quad) => {
      const [a, b, c, d] = quad
        .vertices()
        .map(
          (vertex) =>
            new Vertex(
              vertex.pos,
              vertex.color,
              vertex.texture,
              vertex.textureLimit,
              undefined,
              undefined,
            ),
        );
      return new Quad(a, b, c, d);
    }),
  );
}

function objMesh(groups: MeshPiece[], resources: Resources): Mesh {
  let mesh = built.get(groups);
  if (!mesh) {
    mesh = buildObjMesh(groups, resources);
    built.set(groups, mesh);
  }
  return copyOf(mesh);
}

function buildObjMesh(groups: MeshPiece[], resources: Resources): Mesh {
  const mesh = new Mesh();
  for (const group of groups) {
    const [u0, v0, u1, v1] = resources.getTextureUV(
      Identifier.parse(group.texture),
    );
    const corner = (at: number) => {
      const [x, y, z, u, v] = group.corners.subarray(at, at + CORNER);
      return new Vertex(
        new Vector(x, y, z),
        [...WHITE],
        [u0 + u * (u1 - u0), v0 + v * (v1 - v0)],
        [u0, v0, u1, v1],
        undefined,
        undefined,
      );
    };
    for (
      let at = 0;
      at + 3 * CORNER <= group.corners.length;
      at += 3 * CORNER
    ) {
      const last = at + 2 * CORNER;
      mesh.quads.push(
        new Quad(corner(at), corner(at + CORNER), corner(last), corner(last)),
      );
    }
  }
  return mesh;
}

function modelMesh(model: string, resources: MeshResources): Mesh | null {
  const groups = resources.getMeshModel(model);
  if (groups) return objMesh(groups, resources);
  const blockModel = resources.getBlockModel(Identifier.parse(model));
  if (!blockModel) return null;
  return blockModel.getMesh(resources, Cull.none()).transform(SIXTEENTH);
}

export function partsMesh(parts: Part[], resources: MeshResources): Mesh {
  const mesh = new Mesh();
  for (const part of parts) {
    const placed = modelMesh(part.model, resources);
    if (placed) mesh.merge(placed.transform(new Float32Array(part.transform)));
  }
  return mesh;
}

export function installParts() {
  const original = SpecialRenderers.getBlockMesh;
  const renderers = SpecialRenderers as { getBlockMesh: typeof original };
  renderers.getBlockMesh = (block, nbt, atlas, hidden) => {
    const mesh = original(block, nbt, atlas, hidden);
    return nbt instanceof PartsTag
      ? mesh.merge(partsMesh(nbt.parts, atlas as MeshResources))
      : mesh;
  };
}
