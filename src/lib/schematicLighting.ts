import { mat4, vec3 } from "gl-matrix";
import {
  BlockPos,
  Direction,
  type BlockState,
  type StructureProvider,
} from "deepslate/core";
import { Vector } from "deepslate/math";
import {
  BlockColors,
  BlockModel,
  ChunkBuilder,
  Mesh,
  ShaderProgram,
  StructureRenderer,
  type Cull,
  type Quad,
  type Resources,
  type Vertex,
} from "deepslate/render";

export type OpaqueAt = (x: number, y: number, z: number) => boolean;

/** The material index of the block at a position, -1 where there is none. */
export type MaterialAt = (x: number, y: number, z: number) => number;

export interface Extent {
  low: [number, number, number];
  high: [number, number, number];
}

export type BlockFinish = (mesh: Mesh, pos: BlockPos) => void;

export type WetAt = (x: number, y: number, z: number) => boolean;

export interface Water {
  /** Whether a position holds water: a water block, a block that always stands in water such as kelp, or a waterlogged block. */
  wetAt: WetAt;
  /** Whether a position holds a block made waterlogged by its `waterlogged` property, whose water is drawn here instead of by deepslate. */
  soakedAt: WetAt;
  /** The atlas rectangles of the water textures, which tell a block's water apart from the block. */
  tiles: [number, number, number, number][];
}

/** The index of a cell in the structure's grid, which the animation's appear times are kept by. */
export type CellOf = (x: number, y: number, z: number) => number;

export interface Lighting {
  extent: Extent;
  opaqueAt: OpaqueAt;
  materialAt: MaterialAt;
  retexture?: BlockFinish;
  water?: Water;
  cellOf?: CellOf;
  /** Whether a block keeps every face toward its neighbours, so that an animation that hides some of them leaves no holes. Such a build has no smooth lighting either, as the neighbours it would darken toward come and go. */
  loose?: () => boolean;
}

/** The animation's state in the renderer: blocks whose appear time is below `build` are drawn, each one growing over `span`; `explode` moves them apart. */
export interface Animated {
  build: number;
  span: number;
  explode: number;
}

export interface SunFrame {
  matrix: mat4;
  texel: number;
  depthRange: number;
}

interface Finishing {
  finishChunkMesh(mesh: Mesh, pos: BlockPos): void;
  needsCull(
    block: { pos: BlockPos; state: BlockState },
    dir: Direction,
  ): boolean;
}

interface Chunk {
  mesh: Mesh;
  transparentMesh: Mesh;
}

interface Chunked {
  chunks: Chunk[][][];
  chunkSize: vec3;
  getChunk(pos: vec3): Chunk;
}

interface BufferOptions {
  pos?: boolean;
  color?: boolean;
  texture?: boolean;
  normal?: boolean;
  blockPos?: boolean;
}

type Writer = (vertex: Vertex, out: Float32Array, at: number) => void;

const VERTICES_PER_QUAD = 4;
const INDICES_PER_QUAD = 6;
const WATER_SURFACE = 14.2;
const WATER_INSET = 0.25;
const WATER_SCALE = mat4.fromScaling(mat4.create(), [1 / 16, 1 / 16, 1 / 16]);

function upload(
  gl: WebGLRenderingContext,
  buffer: WebGLBuffer | undefined,
  target: number,
  data: BufferSource,
): WebGLBuffer {
  const made = buffer ?? gl.createBuffer();
  if (!made) throw new Error("no buffer for a chunk mesh");
  gl.bindBuffer(target, made);
  gl.bufferData(target, data, gl.DYNAMIC_DRAW);
  return made;
}

function fillQuads(
  gl: WebGLRenderingContext,
  quads: Quad[],
  buffer: WebGLBuffer | undefined,
  size: number,
  write: Writer,
): WebGLBuffer | undefined {
  if (quads.length === 0) {
    if (buffer) gl.deleteBuffer(buffer);
    return undefined;
  }
  const data = new Float32Array(quads.length * VERTICES_PER_QUAD * size);
  let at = 0;
  for (const quad of quads) {
    write(quad.v1, data, at);
    write(quad.v2, data, at + size);
    write(quad.v3, data, at + 2 * size);
    write(quad.v4, data, at + 3 * size);
    at += VERTICES_PER_QUAD * size;
  }
  return upload(gl, buffer, gl.ARRAY_BUFFER, data);
}

/** A mesh whose buffers are filled straight into typed arrays: deepslate's own rebuild flattens arrays per vertex and took most of a build. */
export class FastMesh extends Mesh {
  /** The appear time of each cell, written into the third component of `blockPos`. */
  appear: Float32Array | null = null;

  private writeBlockPos(
    fill: (
      buffer: WebGLBuffer | undefined,
      size: number,
      write: Writer,
    ) => WebGLBuffer | undefined,
  ): void {
    const appear = this.appear;
    this.blockPosBuffer = fill(this.blockPosBuffer, 3, (vertex, out, at) => {
      const cell = vertex.blockPos?.y ?? 0;
      out[at] = vertex.blockPos?.x ?? NO_HIGHLIGHT;
      out[at + 1] = cell;
      out[at + 2] = appear?.[cell] ?? 0;
    });
  }

  /** Writes the appear times again without touching the geometry. */
  refreshAppear(gl: WebGLRenderingContext): void {
    if (this.lines.length > 0 || this.quads.length === 0) return;
    this.writeBlockPos((buffer, size, write) =>
      fillQuads(gl, this.quads, buffer, size, write),
    );
  }

  rebuild(gl: WebGLRenderingContext, options: BufferOptions): this {
    if (this.lines.length > 0) return super.rebuild(gl, options);
    const quads = this.quads;
    const count = quads.length;
    const fill = (
      buffer: WebGLBuffer | undefined,
      size: number,
      write: Writer,
    ): WebGLBuffer | undefined => fillQuads(gl, quads, buffer, size, write);
    if (options.pos) {
      this.posBuffer = fill(this.posBuffer, 3, (vertex, out, at) => {
        out[at] = vertex.pos.x;
        out[at + 1] = vertex.pos.y;
        out[at + 2] = vertex.pos.z;
      });
    }
    if (options.color) {
      this.colorBuffer = fill(this.colorBuffer, 3, (vertex, out, at) => {
        out[at] = vertex.color[0];
        out[at + 1] = vertex.color[1];
        out[at + 2] = vertex.color[2];
      });
    }
    if (options.texture) {
      this.textureBuffer = fill(this.textureBuffer, 2, (vertex, out, at) => {
        out[at] = vertex.texture?.[0] ?? 0;
        out[at + 1] = vertex.texture?.[1] ?? 0;
      });
      this.textureLimitBuffer = fill(
        this.textureLimitBuffer,
        4,
        (vertex, out, at) => {
          const limit = vertex.textureLimit;
          out[at] = limit?.[0] ?? 0;
          out[at + 1] = limit?.[1] ?? 0;
          out[at + 2] = limit?.[2] ?? 0;
          out[at + 3] = limit?.[3] ?? 0;
        },
      );
    }
    if (options.normal) {
      this.normalBuffer = fill(this.normalBuffer, 3, (vertex, out, at) => {
        out[at] = vertex.normal?.x ?? 0;
        out[at + 1] = vertex.normal?.y ?? 0;
        out[at + 2] = vertex.normal?.z ?? 0;
      });
    }
    if (options.blockPos) this.writeBlockPos(fill);
    if (count === 0) {
      if (this.indexBuffer) gl.deleteBuffer(this.indexBuffer);
      this.indexBuffer = undefined;
      return this;
    }
    const indices = new Uint16Array(count * INDICES_PER_QUAD);
    for (let quad = 0; quad < count; quad++) {
      const first = quad * VERTICES_PER_QUAD;
      const at = quad * INDICES_PER_QUAD;
      indices[at] = first;
      indices[at + 1] = first + 1;
      indices[at + 2] = first + 2;
      indices[at + 3] = first;
      indices[at + 4] = first + 2;
      indices[at + 5] = first + 3;
    }
    this.indexBuffer = upload(
      gl,
      this.indexBuffer,
      gl.ELEMENT_ARRAY_BUFFER,
      indices,
    );
    return this;
  }
}

interface RendererOptions {
  chunkSize?: number;
  useInvisibleBlockBuffer?: boolean;
}

const SUN_FROM: [number, number, number] = [-0.3, 0.9, 0.6];
export const SUN = vec3.normalize(vec3.create(), SUN_FROM) as [
  number,
  number,
  number,
];
const SKY = 0.68;
const GROUND = 0.36;
const SUNLIGHT = 0.42;
const OPEN = 1;
const BLOCKED = 0.2;
const FLUSH = 1e-3;
const AXIS = 0.99;
const TEXELS_PER_BLOCK = 12;
const SMALLEST_SHADOW_MAP = 512;
const LARGEST_SHADOW_MAP = 4096;
const SHADOW_PAD = 1;
const NORMAL_OFFSET_TEXELS = 1.5;
const DEPTH_BIAS_TEXELS = 1;
const SHADOW_UNIT = 1;
const NO_HIGHLIGHT = -1;
const DIMMED = 0.22;

const FULL_DAY_ELEVATION = Math.PI * 0.36;
const WHITE_DAY: Daylight = { sun: [1, 1, 1], sky: [1, 1, 1] };
const DAWN_SUN: [number, number, number] = [1, 0.42, 0.18];
const DAWN_SKY: [number, number, number] = [0.38, 0.43, 0.68];
const DROP_BLOCKS = 1.5;
const EXPLODE_SPREAD = 0.35;
const STILL: Animated = { build: 2, span: 1, explode: 0 };

const GHOST_ALPHA = 0.16;
const PLAIN_PASS = 0;
const HIGHLIGHTED_PASS = 1;
const GHOST_PASS = 2;

const HIGHLIGHT_DECL = `
  uniform highp float highlighted;
  varying highp float vMine;
`;

const HIGHLIGHT_VERTEX = `
    float mine = (highlighted < 0.0 || abs(blockPos.x - highlighted) < 0.5) ? 1.0 : 0.0;
    float dim = mine > 0.5 ? 1.0 : ${DIMMED.toFixed(3)};
    vMine = mine;
`;

const GHOST_DECL = `
  uniform highp float ghost;
  varying highp float vMine;
`;

const GHOST_FRAGMENT = `
    if (ghost > 0.5 && ghost < 1.5 && vMine < 0.5) discard;
    if (ghost > 1.5 && vMine > 0.5) discard;
    float alpha = ghost > 1.5 ? texColor.a * ${GHOST_ALPHA.toFixed(3)} : texColor.a;
`;

const ANIMATION_DECL = `
  uniform highp float build;
  uniform highp float span;
  uniform highp float explode;
  uniform highp vec3 extent;

  vec4 animated(vec4 point) {
    if (build > 1.5 && explode < 0.001) return point;
    float row = floor((blockPos.y + 0.5) / extent.z);
    float column = floor((row + 0.5) / extent.y);
    vec3 mid = vec3(column, row - column * extent.y, blockPos.y - row * extent.z) + 0.5;
    float t = clamp((build - blockPos.z) / span, 0.0, 1.0);
    float grow = t * t * (3.0 - 2.0 * t);
    vec3 placed = mid + (point.xyz - mid) * grow;
    placed.y += (1.0 - grow) * ${DROP_BLOCKS.toFixed(3)};
    vec3 away = vec3(mid.x - extent.x * 0.5, mid.y, mid.z - extent.z * 0.5);
    placed += away * explode * ${EXPLODE_SPREAD.toFixed(3)};
    return vec4(placed, 1.0);
  }
`;

const SUN_VERTEX = `
  attribute vec4 vertPos;
  attribute vec2 texCoord;
  attribute vec4 texLimit;
  attribute vec3 vertColor;
  attribute vec3 normal;
  attribute vec3 blockPos;

  uniform mat4 mView;
  uniform mat4 mProj;
  uniform mat4 mLight;
  uniform highp vec3 sunDir;
  uniform highp float normalOffset;
${HIGHLIGHT_DECL}
${ANIMATION_DECL}

  varying highp vec2 vTexCoord;
  varying highp vec4 vTexLimit;
  varying highp vec3 vTintColor;
  varying highp vec3 vNormal;
  varying highp float vOcclusion;
  varying highp vec4 vShadowPos;

  void main(void) {
    vec4 placed = animated(vertPos);
    gl_Position = mProj * mView * placed;
    vTexCoord = texCoord;
    vTexLimit = texLimit;
${HIGHLIGHT_VERTEX}
    vTintColor = vertColor * dim;
    float occlusion = length(normal);
    vec3 n = normal / max(occlusion, 0.0001);
    vNormal = n;
    vOcclusion = occlusion;
    float slope = 1.0 - max(dot(n, sunDir), 0.0);
    vec3 offset = n * normalOffset * (0.5 + slope);
    vShadowPos = mLight * vec4(placed.xyz + offset, 1.0);
  }
`;

const SUN_FRAGMENT = `
  precision highp float;
  varying highp vec2 vTexCoord;
  varying highp vec4 vTexLimit;
  varying highp vec3 vTintColor;
  varying highp vec3 vNormal;
  varying highp float vOcclusion;
  varying highp vec4 vShadowPos;

  uniform sampler2D sampler;
  uniform sampler2D shadowMap;
${GHOST_DECL}
  uniform highp float pixelSize;
  uniform highp float shadowTexel;
  uniform highp float shadowBias;
  uniform highp vec3 sunDir;
  uniform highp vec3 sunColor;
  uniform highp vec3 skyColor;

  float unpack(vec4 stored) {
    return dot(stored, vec4(1.0, 1.0 / 255.0, 1.0 / 65025.0, 1.0 / 16581375.0));
  }

  float sunlight(vec3 shadow) {
    if (shadow.x < 0.0 || shadow.x > 1.0 || shadow.y < 0.0 || shadow.y > 1.0 || shadow.z > 1.0) {
      return 1.0;
    }
    float lit = 0.0;
    for (int dx = -1; dx <= 1; dx++) {
      for (int dy = -1; dy <= 1; dy++) {
        vec2 at = shadow.xy + vec2(float(dx), float(dy)) * shadowTexel;
        lit += unpack(texture2D(shadowMap, at)) < shadow.z ? 0.0 : 1.0;
      }
    }
    return lit / 9.0;
  }

  void main(void) {
    vec4 texColor = texture2D(sampler, clamp(vTexCoord,
      vTexLimit.xy + vec2(0.5, 0.5) * pixelSize,
      vTexLimit.zw - vec2(0.5, 0.5) * pixelSize
    ));
    if (texColor.a < 0.01) discard;
    vec3 normal = normalize(vNormal);
    float facing = dot(normal, sunDir);
    float sun = 0.0;
    if (facing > 0.0) {
      vec3 shadow = vShadowPos.xyz / vShadowPos.w * 0.5 + 0.5;
      sun = facing * sunlight(shadow - vec3(0.0, 0.0, shadowBias));
    }
    float sky = normal.y * 0.5 + 0.5;
    float ambient = ${GROUND.toFixed(3)} + ${(SKY - GROUND).toFixed(3)} * sky;
    vec3 light = (ambient * skyColor + ${SUNLIGHT.toFixed(3)} * sun * sunColor) * vOcclusion;
${GHOST_FRAGMENT}
    gl_FragColor = vec4(texColor.rgb * vTintColor * light, alpha);
  }
`;

const FLAT_VERTEX = `
  attribute vec4 vertPos;
  attribute vec2 texCoord;
  attribute vec4 texLimit;
  attribute vec3 vertColor;
  attribute vec3 normal;
  attribute vec3 blockPos;

  uniform mat4 mView;
  uniform mat4 mProj;
${HIGHLIGHT_DECL}
${ANIMATION_DECL}

  varying highp vec2 vTexCoord;
  varying highp vec4 vTexLimit;
  varying highp vec3 vTintColor;
  varying highp float vLighting;

  void main(void) {
    gl_Position = mProj * mView * animated(vertPos);
    vTexCoord = texCoord;
    vTexLimit = texLimit;
${HIGHLIGHT_VERTEX}
    vTintColor = vertColor * dim;
    vec3 n = normalize(normal);
    vLighting = n.y * 0.2 + abs(n.z) * 0.1 + 0.8;
  }
`;

const FLAT_FRAGMENT = `
  precision highp float;
  varying highp vec2 vTexCoord;
  varying highp vec4 vTexLimit;
  varying highp vec3 vTintColor;
  varying highp float vLighting;

  uniform sampler2D sampler;
  uniform highp float pixelSize;
${GHOST_DECL}

  void main(void) {
    vec4 texColor = texture2D(sampler, clamp(vTexCoord,
      vTexLimit.xy + vec2(0.5, 0.5) * pixelSize,
      vTexLimit.zw - vec2(0.5, 0.5) * pixelSize
    ));
    if (texColor.a < 0.01) discard;
${GHOST_FRAGMENT}
    gl_FragColor = vec4(texColor.xyz * vTintColor * vLighting, alpha);
  }
`;

const DEPTH_VERTEX = `
  attribute vec4 vertPos;
  attribute vec2 texCoord;
  attribute vec4 texLimit;
  attribute vec3 blockPos;

  uniform mat4 mView;
  uniform mat4 mProj;
${ANIMATION_DECL}

  varying highp vec2 vTexCoord;
  varying highp vec4 vTexLimit;

  void main(void) {
    gl_Position = mProj * mView * animated(vertPos);
    vTexCoord = texCoord;
    vTexLimit = texLimit;
  }
`;

const DEPTH_FRAGMENT = `
  precision highp float;
  varying highp vec2 vTexCoord;
  varying highp vec4 vTexLimit;

  uniform sampler2D sampler;
  uniform highp float pixelSize;

  vec4 pack(float depth) {
    vec4 split = fract(depth * vec4(1.0, 255.0, 65025.0, 16581375.0));
    return split - split.yzww * vec4(1.0 / 255.0, 1.0 / 255.0, 1.0 / 255.0, 0.0);
  }

  void main(void) {
    vec4 texColor = texture2D(sampler, clamp(vTexCoord,
      vTexLimit.xy + vec2(0.5, 0.5) * pixelSize,
      vTexLimit.zw - vec2(0.5, 0.5) * pixelSize
    ));
    if (texColor.a < 0.5) discard;
    gl_FragColor = pack(gl_FragCoord.z);
  }
`;

function clamp01(value: number): number {
  return Math.min(1, Math.max(0, value));
}

function cornerShades(
  light: [number, number, number],
  u: number,
  v: number,
  flush: boolean,
  opaqueAt: OpaqueAt,
): [number, number, number, number] {
  const at = (du: number, dv: number) => {
    const probe: [number, number, number] = [...light];
    probe[u] += du;
    probe[v] += dv;
    return opaqueAt(probe[0], probe[1], probe[2]);
  };
  const shade = (blocked: boolean) => (blocked ? BLOCKED : OPEN);
  const center = flush ? shade(at(0, 0)) : OPEN;
  const shades: number[] = [];
  for (const dv of [-1, 1]) {
    for (const du of [-1, 1]) {
      const side1 = at(du, 0);
      const side2 = at(0, dv);
      const corner = (side1 && side2) || at(du, dv);
      shades.push((center + shade(side1) + shade(side2) + shade(corner)) / 4);
    }
  }
  return shades as [number, number, number, number];
}

/** Scales each vertex normal of the block's mesh by the game's smooth lighting value, 1 in the open down to 0.4 in a corner. */
export function occludeMesh(
  mesh: Mesh,
  pos: BlockPos,
  opaqueAt: OpaqueAt,
): void {
  for (const quad of mesh.quads) {
    const normal = quad.v1.normal;
    if (!normal) continue;
    const n = normal.components();
    const axis = n.findIndex((part) => Math.abs(part) > AXIS);
    if (axis < 0) continue;
    const sign = n[axis] > 0 ? 1 : -1;
    const u = axis === 0 ? 1 : 0;
    const v = axis === 2 ? 1 : 2;
    const boundary = pos[axis] + (sign > 0 ? 1 : 0);
    const flush = quad
      .vertices()
      .every(
        (vertex) => Math.abs(vertex.pos.components()[axis] - boundary) < FLUSH,
      );
    const light: [number, number, number] = [pos[0], pos[1], pos[2]];
    if (flush) light[axis] += sign;
    const shades = cornerShades(light, u, v, flush, opaqueAt);
    quad.forEach((vertex) => {
      const point = vertex.pos.components();
      const fu = clamp01(point[u] - pos[u]);
      const fv = clamp01(point[v] - pos[v]);
      const shade =
        shades[0] * (1 - fu) * (1 - fv) +
        shades[1] * fu * (1 - fv) +
        shades[2] * (1 - fu) * fv +
        shades[3] * fu * fv;
      vertex.normal = normal.scale(shade);
    });
  }
}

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

function takeWater(mesh: Mesh, tiles: Water["tiles"]): Quad[] {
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

function translucentMeshAt(builder: ChunkBuilder, pos: BlockPos): Mesh {
  const chunked = builder as unknown as Chunked;
  const size = chunked.chunkSize;
  return chunked.getChunk([
    Math.floor(pos[0] / size[0]),
    Math.floor(pos[1] / size[1]),
    Math.floor(pos[2] / size[2]),
  ]).transparentMesh;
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

export interface Daylight {
  sun: [number, number, number];
  sky: [number, number, number];
}

/** The colour of the sunlight and of the sky's light for a sun direction: warm and dim when the sun stands low, white at noon. */
export function daylight(toward: [number, number, number]): Daylight {
  const t = clamp01(Math.asin(clamp01(toward[1])) / FULL_DAY_ELEVATION);
  const day = t * t * (3 - 2 * t);
  const mix = (low: [number, number, number]) =>
    low.map((part) => part + (1 - part) * day) as [number, number, number];
  return { sun: mix(DAWN_SUN), sky: mix(DAWN_SKY) };
}

/** The side of the square shadow map for an extent: about 12 texels per block, a power of two between 512 and the largest the GPU allows. */
export function shadowMapSize(extent: Extent, largest: number): number {
  const sides = [0, 1, 2].map((axis) => extent.high[axis] - extent.low[axis]);
  const wanted = Math.hypot(...sides) * TEXELS_PER_BLOCK;
  const power = 2 ** Math.ceil(Math.log2(Math.max(1, wanted)));
  return Math.max(
    SMALLEST_SHADOW_MAP,
    Math.min(LARGEST_SHADOW_MAP, largest, power),
  );
}

/** The sun's view and orthographic projection, fitted around the extent, and what one shadow texel spans in blocks. */
export function sunFrame(
  extent: Extent,
  size: number,
  toward: [number, number, number] = SUN,
): SunFrame {
  const center = vec3.fromValues(
    (extent.low[0] + extent.high[0]) / 2,
    (extent.low[1] + extent.high[1]) / 2,
    (extent.low[2] + extent.high[2]) / 2,
  );
  const sides = [0, 1, 2].map((axis) => extent.high[axis] - extent.low[axis]);
  const radius = Math.max(1, Math.hypot(...sides) / 2);
  const eye = vec3.scaleAndAdd(vec3.create(), center, toward, radius * 2 + 1);
  const view = mat4.lookAt(mat4.create(), eye, center, [0, 1, 0]);
  const low = [Infinity, Infinity, Infinity];
  const high = [-Infinity, -Infinity, -Infinity];
  for (const x of [extent.low[0], extent.high[0]]) {
    for (const y of [extent.low[1], extent.high[1]]) {
      for (const z of [extent.low[2], extent.high[2]]) {
        const seen = vec3.transformMat4(vec3.create(), [x, y, z], view);
        for (let axis = 0; axis < 3; axis++) {
          low[axis] = Math.min(low[axis], seen[axis]);
          high[axis] = Math.max(high[axis], seen[axis]);
        }
      }
    }
  }
  const near = -high[2] - SHADOW_PAD;
  const far = -low[2] + SHADOW_PAD;
  const projection = mat4.ortho(
    mat4.create(),
    low[0] - SHADOW_PAD,
    high[0] + SHADOW_PAD,
    low[1] - SHADOW_PAD,
    high[1] + SHADOW_PAD,
    near,
    far,
  );
  const span = Math.max(high[0] - low[0], high[1] - low[1]) + 2 * SHADOW_PAD;
  return {
    matrix: mat4.multiply(mat4.create(), projection, view),
    texel: span / size,
    depthRange: far - near,
  };
}

function chunkMeshes(builder: ChunkBuilder): {
  opaque: Mesh[];
  transparent: Mesh[];
} {
  const chunks = (builder as unknown as Chunked).chunks.flatMap((x) =>
    x.flatMap((y) => y.flatMap((chunk) => chunk ?? [])),
  );
  return {
    opaque: chunks.flatMap((chunk) => (chunk.mesh.isEmpty() ? [] : chunk.mesh)),
    transparent: chunks.flatMap((chunk) =>
      chunk.transparentMesh.isEmpty() ? [] : chunk.transparentMesh,
    ),
  };
}

/** A structure renderer that shades with a fixed sun: smooth lighting at the vertices, a sky and ground ambient, and cast shadows from a shadow map. */
export class SunlitRenderer extends StructureRenderer {
  lit = true;
  /** The material index drawn whole while every other block is a faint ghost that hides nothing behind it, or -1 for none. */
  highlight = NO_HIGHLIGHT;
  private readonly builder: ChunkBuilder;
  private readonly textures: Resources;
  private readonly sunProgram: WebGLProgram;
  private readonly flatProgram: WebGLProgram;
  private readonly depthProgram: WebGLProgram;
  private readonly shadowMap: WebGLTexture;
  private readonly shadowFramebuffer: WebGLFramebuffer;
  private readonly shadowDepth: WebGLRenderbuffer;
  private readonly shadowSize: number;
  private readonly extent: Extent;
  private readonly cells: [number, number, number];
  private sun: SunFrame;
  private sunDir: [number, number, number] = SUN;
  private daylight: Daylight = WHITE_DAY;
  private animation: Animated = STILL;
  private appear: Float32Array | null = null;
  private shadowStale = true;
  private viewport: [number, number, number, number] = [0, 0, 1, 1];
  private readonly locations = new Map<WebGLProgram, Map<string, number>>();

  constructor(
    gl: WebGLRenderingContext,
    structure: StructureProvider,
    resources: Resources,
    options: RendererOptions,
    lighting: Lighting,
  ) {
    super(gl, structure, resources, options);
    gl.blendFuncSeparate(
      gl.SRC_ALPHA,
      gl.ONE_MINUS_SRC_ALPHA,
      gl.ONE,
      gl.ONE_MINUS_SRC_ALPHA,
    );
    this.textures = resources;
    this.extent = lighting.extent;
    const [width, height, length] = structure.getSize();
    this.cells = [width, height, length];
    this.builder = new ChunkBuilder(
      gl,
      structure,
      resources,
      options.chunkSize ?? 16,
    );
    finishWith(this.builder, resources, lighting);
    (this as unknown as { chunkBuilder: ChunkBuilder }).chunkBuilder =
      this.builder;
    this.sunProgram = new ShaderProgram(
      gl,
      SUN_VERTEX,
      SUN_FRAGMENT,
    ).getProgram();
    this.flatProgram = new ShaderProgram(
      gl,
      FLAT_VERTEX,
      FLAT_FRAGMENT,
    ).getProgram();
    this.depthProgram = new ShaderProgram(
      gl,
      DEPTH_VERTEX,
      DEPTH_FRAGMENT,
    ).getProgram();
    this.shadowSize = shadowMapSize(
      lighting.extent,
      gl.getParameter(gl.MAX_TEXTURE_SIZE) as number,
    );
    this.sun = sunFrame(lighting.extent, this.shadowSize);
    const texture = gl.createTexture();
    const framebuffer = gl.createFramebuffer();
    const depth = gl.createRenderbuffer();
    if (!texture || !framebuffer || !depth) {
      throw new Error("no shadow map for the sun");
    }
    this.shadowMap = texture;
    this.shadowFramebuffer = framebuffer;
    this.shadowDepth = depth;
    gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.texImage2D(
      gl.TEXTURE_2D,
      0,
      gl.RGBA,
      this.shadowSize,
      this.shadowSize,
      0,
      gl.RGBA,
      gl.UNSIGNED_BYTE,
      null,
    );
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.bindRenderbuffer(gl.RENDERBUFFER, depth);
    gl.renderbufferStorage(
      gl.RENDERBUFFER,
      gl.DEPTH_COMPONENT16,
      this.shadowSize,
      this.shadowSize,
    );
    gl.bindFramebuffer(gl.FRAMEBUFFER, framebuffer);
    gl.framebufferTexture2D(
      gl.FRAMEBUFFER,
      gl.COLOR_ATTACHMENT0,
      gl.TEXTURE_2D,
      texture,
      0,
    );
    gl.framebufferRenderbuffer(
      gl.FRAMEBUFFER,
      gl.DEPTH_ATTACHMENT,
      gl.RENDERBUFFER,
      depth,
    );
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.bindRenderbuffer(gl.RENDERBUFFER, null);
    gl.bindTexture(gl.TEXTURE_2D, null);
  }

  setViewport(x: number, y: number, width: number, height: number): void {
    super.setViewport(x, y, width, height);
    this.viewport = [x, y, width, height];
  }

  updateStructureBuffers(chunkPositions?: vec3[]): void {
    super.updateStructureBuffers(chunkPositions);
    this.shadowStale = true;
  }

  /** Draws the blocks at this point of an animation. */
  setAnimation(next: Animated): void {
    const now = this.animation;
    if (
      now.build === next.build &&
      now.span === next.span &&
      now.explode === next.explode
    ) {
      return;
    }
    this.animation = { ...next };
    this.shadowStale = true;
  }

  /** Gives every block its appear time, by cell, without building the meshes again. */
  setAppear(appear: Float32Array): void {
    this.appear = appear;
    const chunks = (this.builder as unknown as Chunked).chunks.flatMap((x) =>
      x.flatMap((y) => y.flatMap((chunk) => chunk ?? [])),
    );
    for (const chunk of chunks) {
      for (const mesh of [chunk.mesh, chunk.transparentMesh]) {
        if (mesh instanceof FastMesh) {
          mesh.appear = appear;
          mesh.refreshAppear(this.gl);
        }
      }
    }
    this.shadowStale = true;
  }

  /** Moves the sun, or puts it back where it stands when the direction is null. */
  setSun(toward: [number, number, number] | null): void {
    const next = toward ?? SUN;
    if (next === this.sunDir) return;
    this.sunDir = next;
    this.daylight = toward ? daylight(toward) : WHITE_DAY;
    this.sun = sunFrame(this.extent, this.shadowSize, next);
    this.shadowStale = true;
  }

  private animate(program: WebGLProgram): void {
    const gl = this.gl;
    const { build, span, explode } = this.animation;
    gl.uniform1f(gl.getUniformLocation(program, "build"), build);
    gl.uniform1f(gl.getUniformLocation(program, "span"), span);
    gl.uniform1f(gl.getUniformLocation(program, "explode"), explode);
    gl.uniform3fv(gl.getUniformLocation(program, "extent"), this.cells);
  }

  drawStructure(viewMatrix: mat4): void {
    const gl = this.gl;
    if (!this.lit) {
      this.setShader(this.flatProgram);
      this.setTexture(this.atlas(), this.pixels());
      this.prepareDraw(viewMatrix);
      gl.uniform1f(
        gl.getUniformLocation(this.flatProgram, "highlighted"),
        this.highlight,
      );
      this.animate(this.flatProgram);
      this.drawPasses(this.flatProgram);
      return;
    }
    if (this.shadowStale) this.drawShadowMap();
    this.setShader(this.sunProgram);
    this.setTexture(this.atlas(), this.pixels());
    this.prepareDraw(viewMatrix);
    gl.uniform1f(this.where("highlighted"), this.highlight);
    this.animate(this.sunProgram);
    this.setUniform("mLight", this.sun.matrix);
    gl.uniform3fv(this.where("sunDir"), this.sunDir);
    gl.uniform3fv(this.where("sunColor"), this.daylight.sun);
    gl.uniform3fv(this.where("skyColor"), this.daylight.sky);
    gl.uniform1f(this.where("shadowTexel"), 1 / this.shadowSize);
    gl.uniform1f(
      this.where("shadowBias"),
      (this.sun.texel * DEPTH_BIAS_TEXELS) / this.sun.depthRange,
    );
    gl.uniform1f(
      this.where("normalOffset"),
      this.sun.texel * NORMAL_OFFSET_TEXELS,
    );
    gl.uniform1i(this.where("shadowMap"), SHADOW_UNIT);
    gl.activeTexture(gl.TEXTURE0 + SHADOW_UNIT);
    gl.bindTexture(gl.TEXTURE_2D, this.shadowMap);
    gl.activeTexture(gl.TEXTURE0);
    this.drawPasses(this.sunProgram);
  }

  private drawPasses(program: WebGLProgram): void {
    const gl = this.gl;
    const ghost = gl.getUniformLocation(program, "ghost");
    const passes =
      this.highlight >= 0 ? [HIGHLIGHTED_PASS, GHOST_PASS] : [PLAIN_PASS];
    for (const pass of passes) {
      gl.uniform1f(ghost, pass);
      if (pass === GHOST_PASS) gl.depthMask(false);
      for (const mesh of this.meshes()) {
        this.drawMesh(mesh, {
          pos: true,
          color: true,
          texture: true,
          normal: true,
          blockPos: true,
        });
      }
      if (pass === GHOST_PASS) gl.depthMask(true);
    }
  }

  protected setVertexAttr(
    name: string,
    size: number,
    buffer: WebGLBuffer | null | undefined,
  ): void {
    if (!buffer) throw new Error(`Expected buffer for ${name}`);
    const gl = this.gl;
    const program = this.program();
    let known = this.locations.get(program);
    if (!known) {
      known = new Map();
      this.locations.set(program, known);
    }
    let location = known.get(name);
    if (location === undefined) {
      location = gl.getAttribLocation(program, name);
      known.set(name, location);
    }
    gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
    gl.vertexAttribPointer(location, size, gl.FLOAT, false, 0, 0);
    gl.enableVertexAttribArray(location);
  }

  /** Gives every listed chunk a fast mesh before it is first built. */
  useFastMeshes(positions: vec3[]): void {
    const chunked = this.builder as unknown as Chunked;
    for (const pos of positions) {
      const chunk = chunked.getChunk(pos);
      const mesh = new FastMesh();
      const transparent = new FastMesh();
      mesh.appear = this.appear;
      transparent.appear = this.appear;
      chunk.mesh = mesh;
      chunk.transparentMesh = transparent;
    }
  }

  dispose(): void {
    const gl = this.gl;
    gl.deleteFramebuffer(this.shadowFramebuffer);
    gl.deleteRenderbuffer(this.shadowDepth);
    gl.deleteTexture(this.shadowMap);
    gl.deleteProgram(this.sunProgram);
    gl.deleteProgram(this.flatProgram);
    gl.deleteProgram(this.depthProgram);
  }

  private drawShadowMap(): void {
    const gl = this.gl;
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.shadowFramebuffer);
    gl.viewport(0, 0, this.shadowSize, this.shadowSize);
    gl.clearColor(1, 1, 1, 1);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.disable(gl.CULL_FACE);
    gl.disable(gl.BLEND);
    this.setShader(this.depthProgram);
    this.setTexture(this.atlas(), this.pixels());
    this.prepareDraw(mat4.create());
    this.setUniform("mProj", this.sun.matrix);
    this.animate(this.depthProgram);
    for (const mesh of chunkMeshes(this.builder).opaque) {
      this.drawMesh(mesh, { pos: true, texture: true, blockPos: true });
    }
    gl.enable(gl.BLEND);
    gl.enable(gl.CULL_FACE);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(...this.viewport);
    this.shadowStale = false;
  }

  private meshes(): Mesh[] {
    const { opaque, transparent } = chunkMeshes(this.builder);
    return opaque.concat(transparent);
  }

  private program(): WebGLProgram {
    return (this as unknown as { activeShader: WebGLProgram }).activeShader;
  }

  private where(name: string): WebGLUniformLocation | null {
    return this.gl.getUniformLocation(this.sunProgram, name);
  }

  private atlas(): WebGLTexture {
    return (this as unknown as { atlasTexture: WebGLTexture }).atlasTexture;
  }

  private pixels(): number | undefined {
    return this.textures.getPixelSize?.();
  }
}
