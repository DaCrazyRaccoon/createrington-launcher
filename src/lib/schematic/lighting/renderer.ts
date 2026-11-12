import { mat4, type vec3 } from "gl-matrix";
import type { StructureProvider } from "deepslate/core";
import {
  ChunkBuilder,
  ShaderProgram,
  StructureRenderer,
  type Resources,
} from "deepslate/render";
import { finishWith } from "./finish";
import { chunkMeshes, FastMesh, NO_HIGHLIGHT, type Chunked } from "./grid";
import {
  DEPTH_FRAGMENT,
  DEPTH_VERTEX,
  FLAT_FRAGMENT,
  FLAT_VERTEX,
  SUN_FRAGMENT,
  SUN_VERTEX,
} from "./shaders";
import { daylight, shadowMapSize, SUN, sunFrame, WHITE_DAY } from "./sun";
import type {
  Animated,
  Daylight,
  Extent,
  Lighting,
  PartLighting,
  SunFrame,
} from "./types";

interface RendererOptions {
  chunkSize?: number;
  useInvisibleBlockBuffer?: boolean;
}

interface Part {
  builder: ChunkBuilder;
  placement: mat4;
  cells: [number, number, number];
  appear: Float32Array | null;
}

const MAIN = 0;
const DEFAULT_CHUNK = 16;
const LAYERS = ["opaque", "transparent"] as const;

const NORMAL_OFFSET_TEXELS = 1.5;
const DEPTH_BIAS_TEXELS = 1;
const SHADOW_UNIT = 1;
const STILL: Animated = { build: 2, span: 1, explode: 0 };
const PLAIN_PASS = 0;
const HIGHLIGHTED_PASS = 1;
const GHOST_PASS = 2;

export class SunlitRenderer extends StructureRenderer {
  lit = true;
  highlight = NO_HIGHLIGHT;
  private readonly parts: Part[];
  private readonly chunkSize: number;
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
    this.chunkSize = options.chunkSize ?? DEFAULT_CHUNK;
    const builder = new ChunkBuilder(gl, structure, resources, this.chunkSize);
    finishWith(builder, resources, lighting);
    (this as unknown as { chunkBuilder: ChunkBuilder }).chunkBuilder = builder;
    this.parts = [
      { builder, placement: mat4.create(), cells: this.cells, appear: null },
    ];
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

  addPart(
    structure: StructureProvider,
    lighting: PartLighting,
    placement: mat4,
  ): number {
    const builder = new ChunkBuilder(
      this.gl,
      structure,
      this.textures,
      this.chunkSize,
    );
    finishWith(builder, this.textures, lighting);
    const [width, height, length] = structure.getSize();
    this.parts.push({
      builder,
      placement,
      cells: [width, height, length],
      appear: null,
    });
    return this.parts.length - 1;
  }

  updateStructureBuffers(chunkPositions?: vec3[], part = MAIN): void {
    this.parts[part].builder.updateStructureBuffers(chunkPositions);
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

  setAppear(appear: Float32Array, part = MAIN): void {
    const { builder } = this.parts[part];
    this.parts[part].appear = appear;
    const chunks = (builder as unknown as Chunked).chunks.flatMap((x) =>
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
    gl.uniform3fv(gl.getUniformLocation(program, "whole"), this.cells);
  }

  private place(program: WebGLProgram, part: Part): void {
    const gl = this.gl;
    gl.uniform3fv(gl.getUniformLocation(program, "extent"), part.cells);
    gl.uniformMatrix4fv(
      gl.getUniformLocation(program, "mModel"),
      false,
      part.placement,
    );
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
    const drawn = this.parts.map((part) => ({
      part,
      meshes: chunkMeshes(part.builder),
    }));
    for (const pass of passes) {
      gl.uniform1f(ghost, pass);
      if (pass === GHOST_PASS) gl.depthMask(false);
      for (const layer of LAYERS) {
        for (const { part, meshes } of drawn) {
          if (meshes[layer].length === 0) continue;
          this.place(program, part);
          for (const mesh of meshes[layer]) {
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

  useFastMeshes(positions: vec3[], part = MAIN): void {
    const { builder, appear } = this.parts[part];
    const chunked = builder as unknown as Chunked;
    for (const pos of positions) {
      const chunk = chunked.getChunk(pos);
      const mesh = new FastMesh();
      const transparent = new FastMesh();
      mesh.appear = appear;
      transparent.appear = appear;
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
    for (const part of this.parts) {
      this.place(this.depthProgram, part);
      for (const mesh of chunkMeshes(part.builder).opaque) {
        this.drawMesh(mesh, { pos: true, texture: true, blockPos: true });
      }
    }
    gl.enable(gl.BLEND);
    gl.enable(gl.CULL_FACE);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(...this.viewport);
    this.shadowStale = false;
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
