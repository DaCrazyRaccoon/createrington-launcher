import { mat4, type vec3 } from "gl-matrix";
import type { StructureProvider } from "deepslate/core";
import {
  ShaderProgram,
  StructureRenderer,
  type Mesh,
  type Resources,
} from "deepslate/render";
import { BUILT } from "../animation";
import {
  FastMesh,
  MOST_QUADS,
  NO_HIGHLIGHT,
  quadIndices,
  type Packed,
} from "./mesh";
import { ChunkMesher } from "./mesher";
import {
  DEPTH_FRAGMENT,
  DEPTH_VERTEX,
  FLAT_FRAGMENT,
  FLAT_VERTEX,
  SUN_FRAGMENT,
  SUN_VERTEX,
} from "./shaders";
import { daylight, shadowMapSize, SUN, sunFrame, WHITE_DAY } from "./sun";
import type { Bounds, Vec3 } from "../vectors";
import type {
  Animated,
  Daylight,
  MeshedBlock,
  PartLighting,
  SunFrame,
} from "./types";

interface RendererOptions {
  chunkSize?: number;
  useInvisibleBlockBuffer?: boolean;
}

interface Faces {
  opaque: FastMesh[];
  translucent: FastMesh[];
}

interface Part {
  mesher: ChunkMesher;
  placement: mat4;
  cells: Vec3;
  appear: Float32Array | null;
  culled: (Faces | undefined)[];
  whole: (Faces | undefined)[];
  order: number[];
  drawn: Faces | null;
}

interface Inherited {
  activeShader: WebGLProgram;
  atlasTexture: WebGLTexture;
  gridMesh: Mesh;
  outlineMesh: Mesh;
  gridShaderProgram: WebGLProgram;
  colorShaderProgram: WebGLProgram;
}

const LAYERS = ["opaque", "translucent"] as const;

const NORMAL_OFFSET_TEXELS = 1.5;
const DEPTH_BIAS_TEXELS = 1;
const SHADOW_UNIT = 1;
const STILL: Animated = { build: BUILT, span: 1, explode: 0 };
const PLAIN_PASS = 0;
const HIGHLIGHTED_PASS = 1;
const GHOST_PASS = 2;

export class SunlitRenderer extends StructureRenderer {
  lit = true;
  highlight = NO_HIGHLIGHT;
  private readonly parts: Part[] = [];
  private readonly textures: Resources;
  private readonly indices: WebGLBuffer;
  private readonly sunProgram: WebGLProgram;
  private readonly flatProgram: WebGLProgram;
  private readonly depthProgram: WebGLProgram;
  private readonly shadowMap: WebGLTexture;
  private readonly shadowFramebuffer: WebGLFramebuffer;
  private readonly shadowDepth: WebGLRenderbuffer;
  private readonly shadowSize: number;
  private readonly extent: Bounds;
  private readonly cells: Vec3;
  private everyFace = false;
  private sun: SunFrame;
  private sunDir: Vec3 = SUN;
  private daylight: Daylight = WHITE_DAY;
  private animation: Animated = STILL;
  private shadowStale = true;
  private viewport: [number, number, number, number] = [0, 0, 1, 1];
  private readonly locations = new Map<WebGLProgram, Map<string, number>>();
  private readonly arrays = new Set<number>();
  private readonly uniforms = new Map<
    WebGLProgram,
    Map<string, WebGLUniformLocation | null>
  >();

  constructor(
    gl: WebGLRenderingContext,
    structure: StructureProvider,
    resources: Resources,
    options: RendererOptions,
    extent: Bounds,
  ) {
    super(gl, structure, resources, options);
    // Alpha blends apart from color: blended alike, a captured picture loses the colors
    // the window shows.
    gl.blendFuncSeparate(
      gl.SRC_ALPHA,
      gl.ONE_MINUS_SRC_ALPHA,
      gl.ONE,
      gl.ONE_MINUS_SRC_ALPHA,
    );
    this.textures = resources;
    this.extent = extent;
    const [width, height, length] = structure.getSize();
    this.cells = [width, height, length];
    this.indices = quadIndices(gl);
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
      extent,
      gl.getParameter(gl.MAX_TEXTURE_SIZE) as number,
    );
    this.sun = sunFrame(extent, this.shadowSize);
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

  get floor(): Mesh {
    return this.inherited().gridMesh;
  }

  setShader(shader: WebGLProgram): void {
    // WebGL keeps the arrays of the last shader on: a deleted buffer left on one breaks the
    // draws of the next.
    if (shader !== this.program()) this.disableArrays();
    super.setShader(shader);
  }

  setViewport(x: number, y: number, width: number, height: number): void {
    super.setViewport(x, y, width, height);
    this.viewport = [x, y, width, height];
  }

  addPart(
    size: Vec3,
    lighting: PartLighting,
    placement: mat4 | null,
    chunks: vec3[],
  ): number {
    const order = chunks
      .map((_, slot) => slot)
      .sort((one, other) => {
        const a = chunks[one];
        const b = chunks[other];
        return a[0] - b[0] || a[1] - b[1] || a[2] - b[2];
      });
    this.parts.push({
      mesher: new ChunkMesher(this.textures, lighting),
      placement: placement ?? mat4.create(),
      cells: [size[0], size[1], size[2]],
      appear: null,
      culled: [],
      whole: [],
      order,
      drawn: null,
    });
    return this.parts.length - 1;
  }

  hasChunk(part: number, slot: number, everyFace: boolean): boolean {
    const { culled, whole } = this.parts[part];
    return (everyFace ? whole : culled)[slot] !== undefined;
  }

  buildChunk(
    index: number,
    slot: number,
    blocks: MeshedBlock[],
    everyFace: boolean,
  ): void {
    const part = this.parts[index];
    const packed = part.mesher.mesh(blocks, everyFace);
    const set = everyFace ? part.whole : part.culled;
    this.free(set[slot]);
    set[slot] = {
      opaque: this.meshesOf(packed.opaque, part.appear),
      translucent: this.meshesOf(packed.translucent, part.appear),
    };
    part.drawn = null;
    this.shadowStale = true;
  }

  showEveryFace(on: boolean): void {
    if (this.everyFace === on) return;
    this.everyFace = on;
    for (const part of this.parts) part.drawn = null;
    this.shadowStale = true;
  }

  trimEveryFace(budgetBytes: number): void {
    let bytes = 0;
    for (const part of this.parts) {
      for (const faces of part.whole) {
        if (!faces) continue;
        for (const layer of LAYERS) {
          for (const mesh of faces[layer]) bytes += mesh.bytes();
        }
      }
    }
    if (bytes <= budgetBytes) return;
    for (const part of this.parts) {
      part.whole.forEach((faces, slot) => {
        if (!faces || !part.culled[slot]) return;
        this.free(faces);
        part.whole[slot] = undefined;
      });
      part.drawn = null;
    }
    this.shadowStale = true;
  }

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

  setAppear(appear: Float32Array, index: number): void {
    const part = this.parts[index];
    part.appear = appear;
    for (const set of [part.culled, part.whole]) {
      for (const faces of set) {
        if (!faces) continue;
        for (const layer of LAYERS) {
          for (const mesh of faces[layer]) {
            mesh.appear = appear;
            mesh.refreshAppear(this.gl);
          }
        }
      }
    }
    this.shadowStale = true;
  }

  setSun(toward: Vec3 | null): void {
    const next = toward ?? SUN;
    if (next === this.sunDir) return;
    this.sunDir = next;
    this.daylight = toward ? daylight(toward) : WHITE_DAY;
    this.sun = sunFrame(this.extent, this.shadowSize, next);
    this.shadowStale = true;
  }

  drawStructure(viewMatrix: mat4): void {
    const gl = this.gl;
    if (!this.lit) {
      this.setShader(this.flatProgram);
      this.setTexture(this.atlas(), this.pixels());
      this.prepareDraw(viewMatrix);
      gl.uniform1f(
        this.uniform(this.flatProgram, "highlighted"),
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

  dispose(): void {
    const gl = this.gl;
    for (const part of this.parts) {
      for (const set of [part.culled, part.whole]) {
        for (const faces of set) this.free(faces);
      }
      part.culled = [];
      part.whole = [];
      part.drawn = null;
    }
    this.disableArrays();
    const { gridMesh, outlineMesh, gridShaderProgram, colorShaderProgram } =
      this.inherited();
    for (const mesh of [gridMesh, outlineMesh]) {
      if (mesh.linePosBuffer) gl.deleteBuffer(mesh.linePosBuffer);
      if (mesh.lineColorBuffer) gl.deleteBuffer(mesh.lineColorBuffer);
      mesh.linePosBuffer = undefined;
      mesh.lineColorBuffer = undefined;
    }
    gl.deleteBuffer(this.indices);
    gl.deleteTexture(this.atlas());
    gl.deleteFramebuffer(this.shadowFramebuffer);
    gl.deleteRenderbuffer(this.shadowDepth);
    gl.deleteTexture(this.shadowMap);
    for (const program of [
      this.sunProgram,
      this.flatProgram,
      this.depthProgram,
      this.shaderProgram,
      gridShaderProgram,
      colorShaderProgram,
    ]) {
      for (const shader of gl.getAttachedShaders(program) ?? []) {
        gl.deleteShader(shader);
      }
      gl.deleteProgram(program);
    }
  }

  // Not deepslate's own: that one asks the GPU for every location again on every draw.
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
    if (location >= 0) this.arrays.add(location);
  }

  private disableArrays(): void {
    for (const location of this.arrays) {
      this.gl.disableVertexAttribArray(location);
    }
    this.arrays.clear();
  }

  private meshesOf(packed: Packed, appear: Float32Array | null): FastMesh[] {
    const meshes: FastMesh[] = [];
    for (let from = 0; from < packed.count; from += MOST_QUADS) {
      const mesh = new FastMesh();
      mesh.appear = appear;
      mesh.fill(
        this.gl,
        packed,
        from,
        Math.min(packed.count, from + MOST_QUADS),
        this.indices,
      );
      meshes.push(mesh);
    }
    return meshes;
  }

  private free(faces: Faces | undefined): void {
    if (!faces) return;
    for (const layer of LAYERS) {
      for (const mesh of faces[layer]) mesh.free(this.gl);
    }
  }

  private facesOf(part: Part): Faces {
    if (part.drawn) return part.drawn;
    const drawn: Faces = { opaque: [], translucent: [] };
    const first = this.everyFace ? part.whole : part.culled;
    const second = this.everyFace ? part.culled : part.whole;
    for (const slot of part.order) {
      const faces = first[slot] ?? second[slot];
      if (!faces) continue;
      for (const layer of LAYERS) {
        for (const mesh of faces[layer]) drawn[layer].push(mesh);
      }
    }
    part.drawn = drawn;
    return drawn;
  }

  private animate(program: WebGLProgram): void {
    const gl = this.gl;
    const { build, span, explode } = this.animation;
    gl.uniform1f(this.uniform(program, "build"), build);
    gl.uniform1f(this.uniform(program, "span"), span);
    gl.uniform1f(this.uniform(program, "explode"), explode);
    gl.uniform3fv(this.uniform(program, "whole"), this.cells);
  }

  private place(program: WebGLProgram, part: Part): void {
    const gl = this.gl;
    gl.uniform3fv(this.uniform(program, "extent"), part.cells);
    gl.uniformMatrix4fv(this.uniform(program, "mModel"), false, part.placement);
  }

  private drawPasses(program: WebGLProgram): void {
    const gl = this.gl;
    const ghost = this.uniform(program, "ghost");
    const passes =
      this.highlight >= 0 ? [HIGHLIGHTED_PASS, GHOST_PASS] : [PLAIN_PASS];
    for (const pass of passes) {
      gl.uniform1f(ghost, pass);
      if (pass === GHOST_PASS) gl.depthMask(false);
      for (const layer of LAYERS) {
        for (const part of this.parts) {
          const meshes = this.facesOf(part)[layer];
          if (meshes.length === 0) continue;
          this.place(program, part);
          for (const mesh of meshes) {
            this.drawMesh(mesh, {
              pos: true,
              color: true,
              texture: true,
              normal: true,
              blockPos: true,
            });
          }
        }
      }
      if (pass === GHOST_PASS) gl.depthMask(true);
    }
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
    for (const part of this.parts) {
      this.place(this.depthProgram, part);
      for (const mesh of this.facesOf(part).opaque) {
        this.drawMesh(mesh, { pos: true, texture: true, blockPos: true });
      }
    }
    gl.enable(gl.BLEND);
    gl.enable(gl.CULL_FACE);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(...this.viewport);
    this.shadowStale = false;
  }

  private inherited(): Inherited {
    return this as unknown as Inherited;
  }

  private program(): WebGLProgram {
    return this.inherited().activeShader;
  }

  private uniform(
    program: WebGLProgram,
    name: string,
  ): WebGLUniformLocation | null {
    let known = this.uniforms.get(program);
    if (!known) {
      known = new Map();
      this.uniforms.set(program, known);
    }
    let location = known.get(name);
    if (location === undefined) {
      location = this.gl.getUniformLocation(program, name);
      known.set(name, location);
    }
    return location;
  }

  private where(name: string): WebGLUniformLocation | null {
    return this.uniform(this.sunProgram, name);
  }

  private atlas(): WebGLTexture {
    return this.inherited().atlasTexture;
  }

  private pixels(): number | undefined {
    return this.textures.getPixelSize?.();
  }
}
