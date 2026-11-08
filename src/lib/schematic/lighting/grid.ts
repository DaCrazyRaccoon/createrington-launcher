import type { vec3 } from "gl-matrix";
import type { BlockPos } from "deepslate/core";
import {
  Mesh,
  type ChunkBuilder,
  type Quad,
  type Vertex,
} from "deepslate/render";

interface Chunk {
  mesh: Mesh;
  transparentMesh: Mesh;
}

export interface Chunked {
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
export const NO_HIGHLIGHT = -1;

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

export function translucentMeshAt(builder: ChunkBuilder, pos: BlockPos): Mesh {
  const chunked = builder as unknown as Chunked;
  const size = chunked.chunkSize;
  return chunked.getChunk([
    Math.floor(pos[0] / size[0]),
    Math.floor(pos[1] / size[1]),
    Math.floor(pos[2] / size[2]),
  ]).transparentMesh;
}

export function chunkMeshes(builder: ChunkBuilder): {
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
