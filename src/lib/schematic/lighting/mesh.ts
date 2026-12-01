import { Mesh, type Quad } from "deepslate/render";

const VERTICES = 4;
const INDICES = 6;
export const POS = 3 * VERTICES;
export const COLOR = 3 * VERTICES;
export const TEXTURE = 2 * VERTICES;
export const LIMIT = 4 * VERTICES;
const NORMAL = 3 * VERTICES;
const BLOCK = 3 * VERTICES;
const FLOAT_BYTES = 4;
const QUAD_BYTES =
  (POS + COLOR + TEXTURE + LIMIT + NORMAL + BLOCK) * FLOAT_BYTES;
const FIRST_ROOM = 256;
export const MOST_QUADS = 65536 / VERTICES;
export const NO_HIGHLIGHT = -1;

function grown(old: Float32Array, length: number): Float32Array<ArrayBuffer> {
  const next = new Float32Array(length);
  next.set(old);
  return next;
}

export class Packed {
  count = 0;
  pos = new Float32Array(0);
  color = new Float32Array(0);
  texture = new Float32Array(0);
  limit = new Float32Array(0);
  normal = new Float32Array(0);
  material = new Float32Array(0);
  cell = new Float32Array(0);
  private room = 0;

  clear(): void {
    this.count = 0;
  }

  reserve(quads: number): void {
    const needed = this.count + quads;
    if (needed <= this.room) return;
    const room = Math.max(needed, this.room * 2, FIRST_ROOM);
    this.pos = grown(this.pos, room * POS);
    this.color = grown(this.color, room * COLOR);
    this.texture = grown(this.texture, room * TEXTURE);
    this.limit = grown(this.limit, room * LIMIT);
    this.normal = grown(this.normal, room * NORMAL);
    this.material = grown(this.material, room);
    this.cell = grown(this.cell, room);
    this.room = room;
  }

  add(quads: Quad[], material: number, cell: number): void {
    this.reserve(quads.length);
    for (const quad of quads) {
      const at = this.count;
      const vertices = [quad.v1, quad.v2, quad.v3, quad.v4];
      for (let corner = 0; corner < VERTICES; corner++) {
        const vertex = vertices[corner];
        const three = (at * VERTICES + corner) * 3;
        this.pos[three] = vertex.pos.x;
        this.pos[three + 1] = vertex.pos.y;
        this.pos[three + 2] = vertex.pos.z;
        this.color[three] = vertex.color[0];
        this.color[three + 1] = vertex.color[1];
        this.color[three + 2] = vertex.color[2];
        this.normal[three] = vertex.normal?.x ?? 0;
        this.normal[three + 1] = vertex.normal?.y ?? 0;
        this.normal[three + 2] = vertex.normal?.z ?? 0;
        const two = (at * VERTICES + corner) * 2;
        this.texture[two] = vertex.texture?.[0] ?? 0;
        this.texture[two + 1] = vertex.texture?.[1] ?? 0;
        const four = (at * VERTICES + corner) * 4;
        const limit = vertex.textureLimit;
        this.limit[four] = limit?.[0] ?? 0;
        this.limit[four + 1] = limit?.[1] ?? 0;
        this.limit[four + 2] = limit?.[2] ?? 0;
        this.limit[four + 3] = limit?.[3] ?? 0;
      }
      this.material[at] = material;
      this.cell[at] = cell;
      this.count++;
    }
  }
}

export function quadIndices(gl: WebGLRenderingContext): WebGLBuffer {
  const indices = new Uint16Array(MOST_QUADS * INDICES);
  for (let quad = 0; quad < MOST_QUADS; quad++) {
    const first = quad * VERTICES;
    const at = quad * INDICES;
    indices[at] = first;
    indices[at + 1] = first + 1;
    indices[at + 2] = first + 2;
    indices[at + 3] = first;
    indices[at + 4] = first + 2;
    indices[at + 5] = first + 3;
  }
  const buffer = gl.createBuffer();
  if (!buffer) throw new Error("no buffer for the quad indices");
  gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, buffer);
  gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, indices, gl.STATIC_DRAW);
  return buffer;
}

function upload(
  gl: WebGLRenderingContext,
  buffer: WebGLBuffer | undefined,
  data: Float32Array,
): WebGLBuffer {
  const made = buffer ?? gl.createBuffer();
  if (!made) throw new Error("no buffer for a chunk mesh");
  gl.bindBuffer(gl.ARRAY_BUFFER, made);
  gl.bufferData(gl.ARRAY_BUFFER, data, gl.STATIC_DRAW);
  return made;
}

export class FastMesh extends Mesh {
  appear: Float32Array | null = null;
  private count = 0;
  private material = new Float32Array(0);
  private cell = new Float32Array(0);

  isEmpty(): boolean {
    return this.count === 0;
  }

  quadVertices(): number {
    return this.count * VERTICES;
  }

  quadIndices(): number {
    return this.count * INDICES;
  }

  bytes(): number {
    return this.count * QUAD_BYTES;
  }

  fill(
    gl: WebGLRenderingContext,
    packed: Packed,
    from: number,
    to: number,
    indices: WebGLBuffer,
  ): void {
    this.count = to - from;
    this.posBuffer = upload(
      gl,
      this.posBuffer,
      packed.pos.subarray(from * POS, to * POS),
    );
    this.colorBuffer = upload(
      gl,
      this.colorBuffer,
      packed.color.subarray(from * COLOR, to * COLOR),
    );
    this.textureBuffer = upload(
      gl,
      this.textureBuffer,
      packed.texture.subarray(from * TEXTURE, to * TEXTURE),
    );
    this.textureLimitBuffer = upload(
      gl,
      this.textureLimitBuffer,
      packed.limit.subarray(from * LIMIT, to * LIMIT),
    );
    this.normalBuffer = upload(
      gl,
      this.normalBuffer,
      packed.normal.subarray(from * NORMAL, to * NORMAL),
    );
    // Copies: the mesher fills `packed` again for the next chunk, and a subarray would take
    // on that chunk's blocks.
    this.material = packed.material.slice(from, to);
    this.cell = packed.cell.slice(from, to);
    this.indexBuffer = indices;
    this.refreshAppear(gl);
  }

  refreshAppear(gl: WebGLRenderingContext): void {
    if (this.count === 0) return;
    const appear = this.appear;
    const data = new Float32Array(this.count * BLOCK);
    for (let quad = 0; quad < this.count; quad++) {
      const material = this.material[quad];
      const cell = this.cell[quad];
      const shown = appear?.[cell] ?? 0;
      for (let corner = 0; corner < VERTICES; corner++) {
        const at = (quad * VERTICES + corner) * 3;
        data[at] = material;
        data[at + 1] = cell;
        data[at + 2] = shown;
      }
    }
    this.blockPosBuffer = upload(gl, this.blockPosBuffer, data);
  }

  free(gl: WebGLRenderingContext): void {
    for (const buffer of [
      this.posBuffer,
      this.colorBuffer,
      this.textureBuffer,
      this.textureLimitBuffer,
      this.normalBuffer,
      this.blockPosBuffer,
    ]) {
      if (buffer) gl.deleteBuffer(buffer);
    }
    this.posBuffer = undefined;
    this.colorBuffer = undefined;
    this.textureBuffer = undefined;
    this.textureLimitBuffer = undefined;
    this.normalBuffer = undefined;
    this.blockPosBuffer = undefined;
    this.indexBuffer = undefined;
    this.count = 0;
    this.material = new Float32Array(0);
    this.cell = new Float32Array(0);
  }
}
