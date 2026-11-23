import { mat4 } from "gl-matrix";
import { Identifier, type BlockState } from "deepslate/core";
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
import type { MeshGroup } from "../generated/MeshGroup";
import type { PaletteBlock } from "../generated/PaletteBlock";
import type { Part } from "../generated/Part";
import type { Vec3 } from "./vectors";

export interface MeshPiece {
  texture: string;
  corners: Float32Array;
}

export interface MeshResources extends Resources {
  getMeshModel: (id: string) => MeshPiece[] | undefined;
}

const WHITE: Vec3 = [1, 1, 1];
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

const PARTS_ONLY = "/parts";

export function drawnName(block: PaletteBlock, name: string): string {
  return block.partsOnly ? `${block.name}${PARTS_ONLY}` : name;
}

export function shiftOf(block: PaletteBlock): mat4 | null {
  return block.shift ? mat4.fromTranslation(mat4.create(), block.shift) : null;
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

type Rect = [number, number, number, number];

export interface TextureSwap {
  from: Rect;
  to: Rect;
}

const INSIDE = 1e-6;

export function textureSwaps(
  swapped: Record<string, string>,
  resources: Resources,
): TextureSwap[] {
  return Object.entries(swapped).map(([from, to]) => ({
    from: resources.getTextureUV(Identifier.parse(from)) as Rect,
    to: resources.getTextureUV(Identifier.parse(to)) as Rect,
  }));
}

function isWithin([u0, v0, u1, v1]: Rect, limit: Rect): boolean {
  return (
    limit[0] >= u0 - INSIDE &&
    limit[1] >= v0 - INSIDE &&
    limit[2] <= u1 + INSIDE &&
    limit[3] <= v1 + INSIDE
  );
}

function moved(
  [u0, v0, u1, v1]: Rect,
  [x0, y0, x1, y1]: Rect,
  u: number,
  v: number,
): [number, number] {
  return [
    x0 + ((u - u0) / (u1 - u0)) * (x1 - x0),
    y0 + ((v - v0) / (v1 - v0)) * (y1 - y0),
  ];
}

export function swapTextures(mesh: Mesh, swaps: TextureSwap[]): void {
  const seen = new Set<Vertex>();
  for (const quad of mesh.quads) {
    for (const vertex of quad.vertices()) {
      if (seen.has(vertex)) continue;
      seen.add(vertex);
      const { texture, textureLimit } = vertex;
      if (!texture || !textureLimit) continue;
      const swap = swaps.find(({ from }) => isWithin(from, textureLimit));
      if (!swap) continue;
      vertex.texture = moved(swap.from, swap.to, texture[0], texture[1]);
      vertex.textureLimit = [
        ...moved(swap.from, swap.to, textureLimit[0], textureLimit[1]),
        ...moved(swap.from, swap.to, textureLimit[2], textureLimit[3]),
      ];
    }
  }
}

export function variantTransform(turnX: number, turnY: number): mat4 {
  const transform = mat4.create();
  mat4.translate(transform, transform, [0.5, 0.5, 0.5]);
  mat4.rotateY(transform, transform, -(turnY * Math.PI) / 180);
  mat4.rotateX(transform, transform, -(turnX * Math.PI) / 180);
  mat4.translate(transform, transform, [-0.5, -0.5, -0.5]);
  return transform;
}

export function objVariantsMesh(
  block: BlockState,
  resources: MeshResources,
): Mesh {
  const mesh = new Mesh();
  const definition = resources.getBlockDefinition(block.getName());
  if (!definition) return mesh;
  let variants;
  try {
    variants = definition.getModelVariants(block.getProperties());
  } catch {
    return mesh;
  }
  for (const variant of variants) {
    const groups = resources.getMeshModel(
      Identifier.parse(variant.model).toString(),
    );
    if (!groups) continue;
    mesh.merge(
      objMesh(groups, resources).transform(
        variantTransform(variant.x ?? 0, variant.y ?? 0),
      ),
    );
  }
  return mesh;
}

export function installParts() {
  const original = SpecialRenderers.getBlockMesh;
  const renderers = SpecialRenderers as { getBlockMesh: typeof original };
  renderers.getBlockMesh = (block, nbt, atlas, hidden) => {
    const resources = atlas as MeshResources;
    const mesh = original(block, nbt, atlas, hidden).merge(
      objVariantsMesh(block, resources),
    );
    return nbt instanceof PartsTag
      ? mesh.merge(partsMesh(nbt.parts, resources))
      : mesh;
  };
}
