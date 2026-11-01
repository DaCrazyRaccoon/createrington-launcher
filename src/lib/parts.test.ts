import { describe, expect, it } from "vitest";
import { BlockModel } from "deepslate/render";
import { Identifier } from "deepslate/core";
import type { MeshGroup } from "./generated/MeshGroup";
import { partsMesh, partsTag, type MeshResources } from "./parts";

const TRIANGLE: MeshGroup[] = [
  {
    texture: "create:block/bogey/wheel",
    corners: [0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 0, 1, 0, 1, 0],
  },
];

const SHAFT = BlockModel.fromJson({
  textures: { axis: "create:block/axis" },
  elements: [
    {
      from: [6, 0, 6],
      to: [10, 16, 10],
      faces: { up: { texture: "#axis" } },
    },
  ],
});

function resources(models: Record<string, MeshGroup[]>): MeshResources {
  return {
    getBlockDefinition: () => null,
    getBlockModel: (id: Identifier) =>
      id.toString() === "create:block/shaft" ? SHAFT : null,
    getTextureUV: () => [0.5, 0, 1, 0.25],
    getTextureAtlas: () => ({}) as ImageData,
    getPixelSize: () => 1 / 64,
    getBlockFlags: () => null,
    getBlockProperties: () => null,
    getDefaultBlockProperties: () => null,
    getMeshModel: (id) => models[id],
  };
}

function moved(x: number, y: number, z: number): number[] {
  return [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, x, y, z, 1];
}

function corners(mesh: ReturnType<typeof partsMesh>) {
  return mesh.quads.map((quad) =>
    quad.vertices().map((vertex) => vertex.pos.components().map((n) => n + 0)),
  );
}

describe("partsMesh", () => {
  it("draws an OBJ model's triangles where the part's matrix puts them", () => {
    const mesh = partsMesh(
      [
        {
          model: "create:block/track/bogey/bogey_wheel",
          transform: moved(2, 3, 4),
        },
      ],
      resources({ "create:block/track/bogey/bogey_wheel": TRIANGLE }),
    );
    expect(corners(mesh)).toEqual([
      [
        [2, 3, 4],
        [2, 4, 5],
        [2, 4, 4],
        [2, 4, 4],
      ],
    ]);
    const [first, second] = mesh.quads[0].vertices();
    expect(first.texture).toEqual([0.5, 0]);
    expect(first.textureLimit).toEqual([0.5, 0, 1, 0.25]);
    expect(second.texture).toEqual([1, 0.25]);
  });

  it("draws a model of boxes in blocks, not sixteenths", () => {
    const mesh = partsMesh(
      [{ model: "create:block/shaft", transform: moved(0, 1, 0) }],
      resources({}),
    );
    const [top] = corners(mesh);
    for (const [x, y, z] of top) {
      expect(y).toBeCloseTo(2);
      expect(x).toBeGreaterThanOrEqual(0.375 - 1e-6);
      expect(z).toBeLessThanOrEqual(0.625 + 1e-6);
    }
  });

  it("draws nothing for a model the jars do not have", () => {
    expect(
      partsMesh(
        [{ model: "railways:block/bogey/gone", transform: moved(0, 0, 0) }],
        resources({}),
      ).isEmpty(),
    ).toBe(true);
  });
});

describe("partsTag", () => {
  it("tags only a block with parts", () => {
    const block = { name: "create:small_bogey", properties: {}, materials: {} };
    expect(partsTag({ ...block, parts: [] })).toBeUndefined();
    expect(
      partsTag({
        ...block,
        parts: [{ model: "create:block/shaft", transform: moved(0, 0, 0) }],
      }),
    ).toBeDefined();
  });
});
