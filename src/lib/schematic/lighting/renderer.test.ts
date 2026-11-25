import { describe, expect, it } from "vitest";
import type { StructureProvider } from "deepslate/core";
import { Mesh, type Resources } from "deepslate/render";
import { SunlitRenderer } from ".";

interface Made {
  kind: "program" | "texture" | "shader" | "buffer";
  id: number;
}

const INHERITED = [
  "activeShader",
  "atlasTexture",
  "gridMesh",
  "outlineMesh",
  "gridShaderProgram",
  "colorShaderProgram",
] as const;

function recordingGl() {
  const deleted: Made[] = [];
  let made = 0;
  const make = (kind: Made["kind"]) => (): Made => ({ kind, id: made++ });
  const own: Record<string, unknown> = {
    canvas: { clientWidth: 1, clientHeight: 1 },
    createProgram: make("program"),
    createTexture: make("texture"),
    createShader: make("shader"),
    createBuffer: make("buffer"),
    createFramebuffer: () => ({}),
    createRenderbuffer: () => ({}),
    getParameter: () => 4096,
    getShaderParameter: () => true,
    getProgramParameter: () => true,
    getAttachedShaders: () => [],
    deleteProgram: (program: Made) => deleted.push(program),
    deleteTexture: (texture: Made) => deleted.push(texture),
  };
  const gl = new Proxy(own, {
    get: (target, name) =>
      name in target
        ? target[name as string]
        : typeof name === "string" && name === name.toUpperCase()
          ? name.length
          : () => undefined,
  }) as unknown as WebGLRenderingContext;
  return { gl, deleted };
}

const STRUCTURE: StructureProvider = {
  getSize: () => [4, 3, 2],
  getBlocks: () => [],
  getBlock: () => null,
};

const RESOURCES = {
  getBlockDefinition: () => null,
  getBlockModel: () => null,
  getTextureUV: () => [0, 0, 1, 1],
  getTextureAtlas: () => ({}) as ImageData,
  getPixelSize: () => 1 / 16,
  getBlockFlags: () => null,
  getBlockProperties: () => null,
  getDefaultBlockProperties: () => null,
} as unknown as Resources;

function rendering() {
  const { gl, deleted } = recordingGl();
  const renderer = new SunlitRenderer(
    gl,
    STRUCTURE,
    RESOURCES,
    { chunkSize: 8, useInvisibleBlockBuffer: false },
    { low: [0, 0, 0], high: [4, 3, 2] },
  );
  const inherited = renderer as unknown as Record<
    (typeof INHERITED)[number],
    unknown
  >;
  return { renderer, inherited, deleted };
}

describe("SunlitRenderer over deepslate's renderer", () => {
  it("finds the six fields it reads off deepslate under the names it knows", () => {
    const { inherited } = rendering();
    for (const field of INHERITED) {
      expect(inherited[field], field).toBeDefined();
    }
    expect(inherited.activeShader).toMatchObject({ kind: "program" });
    expect(inherited.gridShaderProgram).toMatchObject({ kind: "program" });
    expect(inherited.colorShaderProgram).toMatchObject({ kind: "program" });
    expect(inherited.atlasTexture).toMatchObject({ kind: "texture" });
    expect(inherited.gridMesh).toBeInstanceOf(Mesh);
    expect(inherited.outlineMesh).toBeInstanceOf(Mesh);
    expect(inherited.gridShaderProgram).not.toBe(inherited.colorShaderProgram);
  });

  it("hands out deepslate's grid mesh as the floor", () => {
    const { renderer, inherited } = rendering();
    expect(renderer.floor).toBe(inherited.gridMesh);
  });

  it("gives back deepslate's programs and atlas with its own", () => {
    const { renderer, inherited, deleted } = rendering();
    renderer.dispose();
    expect(deleted).toContain(inherited.gridShaderProgram);
    expect(deleted).toContain(inherited.colorShaderProgram);
    expect(deleted).toContain(inherited.atlasTexture);
    expect(deleted.filter((made) => made.kind === "program")).toHaveLength(6);
    expect(deleted.filter((made) => made.kind === "texture")).toHaveLength(2);
  });
});
