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
import type { Material } from "../../generated/Material";
import type { PaletteBlock } from "../../generated/PaletteBlock";
import { Context, type Kind } from "./context";
import { fenceGate, slidingDoor, trapdoor } from "./doors";
import {
  lightFace,
  type Box,
  type Piece,
  type Properties,
  type Source,
} from "./geometry";
import {
  block,
  byteKind,
  cornerSlice,
  halfLayer,
  layer,
  slab,
  slice,
  stackedHalfLayer,
  verticalHalfLayer,
  verticalSlice,
} from "./layers";
import { beam, cogwheel, headstock, shaft } from "./mechanical";
import { board, panel, pressurePlate, step, verticalStep } from "./panels";
import {
  advancedSlopeLayer,
  slopeKind,
  slopeLayer,
  verticalSlope,
} from "./slopes";
import { stairs } from "./stairs";
import { wall } from "./walls";
import type { Box as PlainBox, Vec3 } from "../vectors";

const UV_EPSILON = 1e-6;
const COPYCAT_BASE = "create:block/copycat_base";
const KEEPS_OWN_MODEL = new Set(["railways:copycat_headstock"]);
export const TRANSLUCENT_COPYCAT = "/translucent";
const COPYCAT_STATE = "/copycat";

const KINDS: Record<string, Kind> = {
  "copycats:copycat_block": block,
  "copycats:copycat_ghost_block": block,
  "copycats:copycat_layer": layer,
  "copycats:copycat_slice": slice,
  "copycats:copycat_vertical_slice": verticalSlice,
  "copycats:copycat_slab": slab,
  "copycats:copycat_half_layer": halfLayer,
  "copycats:copycat_stacked_half_layer": stackedHalfLayer,
  "copycats:copycat_vertical_half_layer": verticalHalfLayer,
  "copycats:copycat_byte": byteKind,
  "copycats:copycat_corner_slice": cornerSlice,
  "railways:copycat_headstock": headstock,
  "copycats:copycat_vertical_step": verticalStep,
  "copycats:copycat_beam": beam,
  "copycats:copycat_shaft": shaft,
  "copycats:copycat_cogwheel": cogwheel,
  "copycats:copycat_slope": slopeKind,
  "copycats:copycat_slope_layer": slopeLayer,
  "copycats:copycat_vertical_slope": verticalSlope,
  "copycatplusadditions:adv_slope_layer": advancedSlopeLayer,
  "copycats:copycat_stairs": stairs,
  "copycats:copycat_wall": wall,
  "copycats:copycat_trapdoor": trapdoor,
  "copycats:copycat_iron_trapdoor": trapdoor,
  "copycats:copycat_fence_gate": fenceGate,
  "copycats:copycat_stone_pressure_plate": pressurePlate,
  "copycats:copycat_wooden_pressure_plate": pressurePlate,
  "copycats:copycat_light_weighted_pressure_plate": pressurePlate,
  "copycats:copycat_heavy_weighted_pressure_plate": pressurePlate,
  "copycats:copycat_sliding_door": slidingDoor,
  "copycats:copycat_board": board,
  "create:copycat_panel": panel,
  "create:copycat_step": step,
};

const SAME_KIND: Record<string, (material: string) => boolean> = {
  "copycats:copycat_shaft": (material) => material === "create:shaft",
  "copycats:copycat_wall": (material) => material.endsWith("_wall"),
  "copycats:copycat_trapdoor": (material) => material.endsWith("trapdoor"),
  "copycats:copycat_iron_trapdoor": (material) => material.endsWith("trapdoor"),
  "copycats:copycat_fence_gate": (material) => material.endsWith("fence_gate"),
  "copycats:copycat_stone_pressure_plate": (material) =>
    material.endsWith("pressure_plate"),
  "copycats:copycat_wooden_pressure_plate": (material) =>
    material.endsWith("pressure_plate"),
  "copycats:copycat_light_weighted_pressure_plate": (material) =>
    material.endsWith("pressure_plate"),
  "copycats:copycat_heavy_weighted_pressure_plate": (material) =>
    material.endsWith("pressure_plate"),
  "copycats:copycat_sliding_door": (material) => material.endsWith("_door"),
};

export function isCopycat(block: PaletteBlock): boolean {
  return block.name in KINDS && Object.keys(block.materials).length > 0;
}

export function copycatStateName(
  block: PaletteBlock,
  translucent: Set<string>,
): string {
  if (!isCopycat(block)) return block.name;
  const seeThrough = Object.values(block.materials).some((material) =>
    translucent.has(material.name),
  );
  return `${block.name}${seeThrough ? TRANSLUCENT_COPYCAT : COPYCAT_STATE}`;
}

function sourceOf(
  material: Material,
  props: Properties,
  resources: Resources,
): Source[] {
  const id = Identifier.parse(material.name);
  const definition = resources.getBlockDefinition(id);
  if (!definition) return [];
  let mesh: Mesh;
  try {
    mesh = definition.getMesh(id, props, resources, resources, Cull.none());
  } catch {
    return [];
  }
  return mesh.quads.map((quad) => {
    const vertices = quad.vertices();
    const v = vertices.map((vertex) => ({
      pos: [vertex.pos.x, vertex.pos.y, vertex.pos.z] as Vec3,
      uv: [vertex.texture?.[0] ?? 0, vertex.texture?.[1] ?? 0] as [
        number,
        number,
      ],
    }));
    const piece: Source = {
      v,
      limit: vertices[0].textureLimit ?? [0, 0, 0, 0],
      color: vertices[0].color,
      noCull: false,
      face: "up",
    };
    piece.face = lightFace(piece);
    return piece;
  });
}

function withoutCopycatBase(
  block: PaletteBlock,
  resources: Resources,
): Source[] {
  const [u0, v0, u1, v1] = resources.getTextureUV(
    Identifier.parse(COPYCAT_BASE),
  );
  const inside = (u: number, v: number) =>
    u >= u0 - UV_EPSILON &&
    u <= u1 + UV_EPSILON &&
    v >= v0 - UV_EPSILON &&
    v <= v1 + UV_EPSILON;
  return sourceOf(block, block.properties, resources).filter(
    ({ limit: [a, b, c, d] }) => !(inside(a, b) && inside(c, d)),
  );
}

class Tag {
  constructor(readonly block: PaletteBlock) {}
}

export function copycatTag(block: PaletteBlock): NbtCompound | undefined {
  return isCopycat(block)
    ? (new Tag(block) as unknown as NbtCompound)
    : undefined;
}

export function installCopycats() {
  const original = SpecialRenderers.getBlockMesh;
  const renderers = SpecialRenderers as { getBlockMesh: typeof original };
  renderers.getBlockMesh = (block, nbt, atlas, hidden) =>
    nbt instanceof Tag
      ? assembleCopycat(nbt.block, atlas as Resources, hidden)
      : original(block, nbt, atlas, hidden);
}

function assemble(
  block: PaletteBlock,
  resources: Resources,
  hidden: Cull,
): { pieces: Piece[]; boxes: Box[] } {
  const kind = KINDS[block.name];
  const pieces: Piece[] = [];
  const boxes: Box[] = [];
  if (KEEPS_OWN_MODEL.has(block.name)) {
    new Context(
      withoutCopycatBase(block, resources),
      pieces,
      hidden,
      boxes,
    ).all();
  }
  if (kind) {
    for (const [part, material] of Object.entries(block.materials)) {
      const same = SAME_KIND[block.name]?.(material.name) ?? false;
      const props = same
        ? { ...material.properties, ...block.properties }
        : material.properties;
      const context = new Context(
        sourceOf(material, props, resources),
        pieces,
        hidden,
        boxes,
      );
      if (same) context.all();
      else kind(block.properties, part, context);
    }
  }
  return { pieces, boxes };
}

export function copycatBoxes(
  block: PaletteBlock,
  resources: Resources,
): PlainBox[] {
  return assemble(block, resources, Cull.none()).boxes.map((box) => ({
    min: box.min,
    max: box.max,
  }));
}

export function assembleCopycat(
  block: PaletteBlock,
  resources: Resources,
  hidden: Cull,
): Mesh {
  const { pieces } = assemble(block, resources, hidden);
  return new Mesh(
    pieces.map(
      (piece) =>
        new Quad(
          ...(piece.v.map(
            (vertex) =>
              new Vertex(
                new Vector(...vertex.pos),
                [...piece.color],
                [...vertex.uv],
                [...piece.limit],
                undefined,
                undefined,
              ),
          ) as [Vertex, Vertex, Vertex, Vertex]),
        ),
    ),
  );
}
