import { mat4 } from "gl-matrix";
import { Direction, type Identifier } from "deepslate/core";
import {
  Mesh,
  SpecialRenderers,
  type BlockDefinition,
  type Cull,
  type Resources,
} from "deepslate/render";
import { COLOR, LIMIT, Packed, POS, TEXTURE } from "./mesh";
import {
  alignedAxis,
  cornerShades,
  isFlush,
  occludeMesh,
  shadeAt,
  type Shades,
} from "./smooth";
import { logError } from "../../uiLog";
import { clamp01, type Vec3 } from "../vectors";
import type { MeshedBlock, PartLighting } from "./types";
import { soakedWater, takeWater } from "./water";

interface Kind {
  name: Identifier;
  text: string;
  definition: BlockDefinition | null;
  opaque: boolean;
  selfCulling: boolean;
  translucent: boolean;
  waterlogged: boolean;
}

interface Template {
  quads: number;
  pos: Float32Array;
  color: Float32Array;
  texture: Float32Array;
  limit: Float32Array;
}

export interface ChunkFaces {
  opaque: Packed;
  translucent: Packed;
}

type Side = [Direction, number, number, number];

const SIDES: Side[] = [
  [Direction.UP, 0, 1, 0],
  [Direction.DOWN, 0, -1, 0],
  [Direction.WEST, -1, 0, 0],
  [Direction.EAST, 1, 0, 0],
  [Direction.NORTH, 0, 0, -1],
  [Direction.SOUTH, 0, 0, 1],
];
const UP = 0;
const MASKS = 1 << SIDES.length;
const VERTICES = 4;
const NOT_ALIGNED = -1;
const SHADE_SLOTS = 12;

function cullOf(mask: number): Cull {
  const cull: Cull = {};
  SIDES.forEach(([direction], side) => {
    cull[direction] = (mask & (1 << side)) !== 0;
  });
  return cull;
}

function templateOf(mesh: Mesh): Template {
  const quads = mesh.quads.length;
  const template: Template = {
    quads,
    pos: new Float32Array(quads * POS),
    color: new Float32Array(quads * COLOR),
    texture: new Float32Array(quads * TEXTURE),
    limit: new Float32Array(quads * LIMIT),
  };
  mesh.quads.forEach((quad, at) => {
    [quad.v1, quad.v2, quad.v3, quad.v4].forEach((vertex, corner) => {
      const three = (at * VERTICES + corner) * 3;
      template.pos[three] = vertex.pos.x;
      template.pos[three + 1] = vertex.pos.y;
      template.pos[three + 2] = vertex.pos.z;
      template.color[three] = vertex.color[0];
      template.color[three + 1] = vertex.color[1];
      template.color[three + 2] = vertex.color[2];
      const two = (at * VERTICES + corner) * 2;
      template.texture[two] = vertex.texture?.[0] ?? 0;
      template.texture[two + 1] = vertex.texture?.[1] ?? 0;
      const four = (at * VERTICES + corner) * 4;
      template.limit[four] = vertex.textureLimit?.[0] ?? 0;
      template.limit[four + 1] = vertex.textureLimit?.[1] ?? 0;
      template.limit[four + 2] = vertex.textureLimit?.[2] ?? 0;
      template.limit[four + 3] = vertex.textureLimit?.[3] ?? 0;
    });
  });
  return template;
}

export class ChunkMesher {
  private readonly kinds: (Kind | undefined)[] = [];
  private readonly templates = new Map<number, Template>();
  private readonly opaque = new Packed();
  private readonly translucent = new Packed();
  private readonly shades: Shades[] = Array.from(
    { length: SHADE_SLOTS },
    (): Shades => [1, 1, 1, 1],
  );
  private readonly shaded = new Uint8Array(SHADE_SLOTS);
  private readonly light: Vec3 = [0, 0, 0];

  constructor(
    private readonly resources: Resources,
    private readonly lighting: PartLighting,
  ) {}

  mesh(blocks: MeshedBlock[], everyFace: boolean): ChunkFaces {
    this.opaque.clear();
    this.translucent.clear();
    const water = this.lighting.water;
    for (const block of blocks) {
      const [x, y, z] = block.pos;
      const kind = this.kindOf(block.palette);
      const soaked = water?.soakedAt(x, y, z) ?? false;
      const wet = water?.wetAt(x, y, z) ?? false;
      let mask = 0;
      for (let side = 0; side < SIDES.length; side++) {
        if (this.isCulled(kind, block, side, everyFace, soaked)) {
          mask |= 1 << side;
        }
      }
      if (wet || soaked) this.build(block, kind, mask, everyFace, soaked, wet);
      else this.place(block, kind, mask, everyFace);
    }
    return { opaque: this.opaque, translucent: this.translucent };
  }

  private kindOf(palette: number): Kind {
    const known = this.kinds[palette];
    if (known) return known;
    const state = this.lighting.stateOf(palette);
    const name = state.getName();
    const flags = this.resources.getBlockFlags(name);
    const kind: Kind = {
      name,
      text: name.toString(),
      definition: this.resources.getBlockDefinition(name),
      opaque: flags?.opaque ?? false,
      selfCulling: flags?.self_culling ?? false,
      translucent: flags?.semi_transparent ?? false,
      waterlogged: state.isWaterlogged(),
    };
    this.kinds[palette] = kind;
    return kind;
  }

  private isCulled(
    kind: Kind,
    block: MeshedBlock,
    side: number,
    everyFace: boolean,
    soaked: boolean,
  ): boolean {
    const [, dx, dy, dz] = SIDES[side];
    const x = block.pos[0] + dx;
    const y = block.pos[1] + dy;
    const z = block.pos[2] + dz;
    if (everyFace) {
      return !soaked && kind.waterlogged
        ? this.isHidden(kind, x, y, z, side)
        : false;
    }
    return soaked
      ? this.lighting.opaqueAt(x, y, z)
      : this.isHidden(kind, x, y, z, side);
  }

  private isHidden(
    kind: Kind,
    x: number,
    y: number,
    z: number,
    side: number,
  ): boolean {
    const palette = this.lighting.paletteAt(x, y, z);
    if (palette < 0) return false;
    const neighbor = this.kindOf(palette);
    if (neighbor.selfCulling && neighbor.text === kind.text) return true;
    if (neighbor.opaque) return !(side === UP && kind.waterlogged);
    return kind.waterlogged && neighbor.waterlogged;
  }

  private blockMesh(block: MeshedBlock, kind: Kind, cull: Cull): Mesh {
    const mesh = new Mesh();
    if (kind.definition) {
      mesh.merge(
        kind.definition.getMesh(
          kind.name,
          block.state.getProperties(),
          this.resources,
          this.resources,
          cull,
        ),
      );
    }
    const special = SpecialRenderers.getBlockMesh(
      block.state,
      block.nbt,
      this.resources,
      cull,
    );
    if (!special.isEmpty()) mesh.merge(special);
    return mesh;
  }

  private templateFor(block: MeshedBlock, kind: Kind, mask: number): Template {
    const key = block.palette * MASKS + mask;
    const known = this.templates.get(key);
    if (known) return known;
    let mesh: Mesh;
    try {
      mesh = this.blockMesh(block, kind, cullOf(mask));
      if (!mesh.isEmpty()) this.lighting.adjust?.(mesh, block.palette);
    } catch (error) {
      logError("warn", "schematic", error, `\nBlock: ${kind.text}`);
      mesh = new Mesh();
    }
    const template = templateOf(mesh);
    this.templates.set(key, template);
    return template;
  }

  private place(
    block: MeshedBlock,
    kind: Kind,
    mask: number,
    everyFace: boolean,
  ): void {
    const template = this.templateFor(block, kind, mask);
    const quads = template.quads;
    if (quads === 0) return;
    const out = kind.translucent ? this.translucent : this.opaque;
    out.reserve(quads);
    const base = out.count;
    out.color.set(template.color, base * COLOR);
    out.texture.set(template.texture, base * TEXTURE);
    out.limit.set(template.limit, base * LIMIT);
    const at = block.pos;
    const [x, y, z] = at;
    const material = this.lighting.materialOf(block.palette);
    const cell = this.lighting.cellOf?.(x, y, z) ?? 0;
    const local = template.pos;
    const pos = out.pos;
    const normal = out.normal;
    const opaqueAt = this.lighting.opaqueAt;
    this.shaded.fill(0);
    for (let quad = 0; quad < quads; quad++) {
      const from = quad * POS;
      const to = (base + quad) * POS;
      for (let corner = 0; corner < VERTICES; corner++) {
        const three = corner * 3;
        pos[to + three] = local[from + three] + x;
        pos[to + three + 1] = local[from + three + 1] + y;
        pos[to + three + 2] = local[from + three + 2] + z;
      }
      const ax = pos[to + 3] - pos[to];
      const ay = pos[to + 4] - pos[to + 1];
      const az = pos[to + 5] - pos[to + 2];
      const bx = pos[to + 6] - pos[to];
      const by = pos[to + 7] - pos[to + 1];
      const bz = pos[to + 8] - pos[to + 2];
      let nx = ay * bz - az * by;
      let ny = az * bx - ax * bz;
      let nz = ax * by - ay * bx;
      if (!(nx === 0 && ny === 0 && nz === 0)) {
        const r = 1 / Math.sqrt(nx * nx + ny * ny + nz * nz);
        nx *= r;
        ny *= r;
        nz *= r;
      }
      const axis = everyFace ? NOT_ALIGNED : alignedAxis(nx, ny, nz);
      if (axis === NOT_ALIGNED) {
        for (let corner = 0; corner < VERTICES; corner++) {
          const three = to + corner * 3;
          normal[three] = nx;
          normal[three + 1] = ny;
          normal[three + 2] = nz;
        }
      } else {
        const along = axis === 0 ? nx : axis === 1 ? ny : nz;
        const sign = along > 0 ? 1 : -1;
        const u = axis === 0 ? 1 : 0;
        const v = axis === 2 ? 1 : 2;
        const boundary = at[axis] + (sign > 0 ? 1 : 0);
        const flush =
          isFlush(pos[to + axis], boundary) &&
          isFlush(pos[to + 3 + axis], boundary) &&
          isFlush(pos[to + 6 + axis], boundary) &&
          isFlush(pos[to + 9 + axis], boundary);
        const slot = axis * 4 + (sign > 0 ? 2 : 0) + (flush ? 1 : 0);
        const shades = this.shades[slot];
        if (this.shaded[slot] === 0) {
          this.light[0] = x;
          this.light[1] = y;
          this.light[2] = z;
          if (flush) this.light[axis] += sign;
          cornerShades(shades, this.light, u, v, flush, opaqueAt);
          this.shaded[slot] = 1;
        }
        for (let corner = 0; corner < VERTICES; corner++) {
          const three = to + corner * 3;
          const fu = clamp01(pos[three + u] - at[u]);
          const fv = clamp01(pos[three + v] - at[v]);
          const shade = shadeAt(shades, fu, fv);
          normal[three] = nx * shade;
          normal[three + 1] = ny * shade;
          normal[three + 2] = nz * shade;
        }
      }
      out.material[base + quad] = material;
      out.cell[base + quad] = cell;
    }
    out.count = base + quads;
  }

  private build(
    block: MeshedBlock,
    kind: Kind,
    mask: number,
    everyFace: boolean,
    soaked: boolean,
    wet: boolean,
  ): void {
    const { water, opaqueAt, adjust } = this.lighting;
    const [x, y, z] = block.pos;
    try {
      const mesh = this.blockMesh(block, kind, cullOf(mask));
      if (mesh.isEmpty()) return;
      adjust?.(mesh, block.palette);
      if (water && soaked) {
        takeWater(mesh, water.tiles);
        mesh.merge(
          soakedWater(block.pos, this.resources, water.wetAt, opaqueAt),
        );
      }
      mesh.transform(mat4.fromTranslation(mat4.create(), block.pos));
      for (const quad of mesh.quads) {
        const normal = quad.normal();
        quad.forEach((vertex) => (vertex.normal = normal));
      }
      if (!everyFace) occludeMesh(mesh, block.pos, opaqueAt);
      const material = this.lighting.materialOf(block.palette);
      const cell = this.lighting.cellOf?.(x, y, z) ?? 0;
      if (water && wet) {
        this.translucent.add(takeWater(mesh, water.tiles), material, cell);
      }
      const out = kind.translucent ? this.translucent : this.opaque;
      out.add(mesh.quads, material, cell);
    } catch (error) {
      logError("warn", "schematic", error, `\nBlock: ${kind.text}`);
    }
  }
}
