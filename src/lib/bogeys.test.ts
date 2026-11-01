import { describe, expect, it } from "vitest";
import { bogeyMesh, isBogey, type MeshResources } from "./bogeys";
import type { MeshGroup } from "./generated/MeshGroup";

const DROP = -1.5 - 1 / 128;

const TRIANGLE: MeshGroup[] = [
  {
    texture: "create:block/bogey/wheel",
    corners: [0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 0, 1, 0, 1, 0],
  },
];

function resources(models: Record<string, MeshGroup[]>): MeshResources {
  return {
    getBlockDefinition: () => null,
    getBlockModel: () => null,
    getTextureUV: () => [0.5, 0, 1, 0.25],
    getTextureAtlas: () => ({}) as ImageData,
    getPixelSize: () => 1 / 64,
    getBlockFlags: () => null,
    getBlockProperties: () => null,
    getDefaultBlockProperties: () => null,
    getMeshModel: (id) => models[id],
  };
}

function corners(mesh: ReturnType<typeof bogeyMesh>) {
  return mesh.quads.map((quad) =>
    quad
      .vertices()
      .slice(0, 3)
      .map((vertex) => vertex.pos.components()),
  );
}

function expectNear(found: number[][][], wanted: number[][][]) {
  expect(found.length).toBe(wanted.length);
  found.forEach((quad, q) =>
    quad.forEach((point, p) =>
      point.forEach((n, axis) => expect(n).toBeCloseTo(wanted[q][p][axis])),
    ),
  );
}

describe("bogeyMesh", () => {
  it("knows Create's two bogeys only", () => {
    expect(isBogey("create:small_bogey")).toBe(true);
    expect(isBogey("create:large_bogey")).toBe(true);
    expect(isBogey("create:shaft")).toBe(false);
  });

  it("hangs the wheels of a small bogey below its block, one pair on each side", () => {
    const mesh = bogeyMesh(
      "create:small_bogey",
      { axis: "z" },
      resources({ "create:block/track/bogey/bogey_wheel": TRIANGLE }),
    );
    const y = 0.5 + DROP + 0.75;
    expectNear(corners(mesh), [
      [
        [0.5, y, 1.5],
        [0.5, y + 1, 2.5],
        [0.5, y + 1, 1.5],
      ],
      [
        [0.5, y, -0.5],
        [0.5, y + 1, 0.5],
        [0.5, y + 1, -0.5],
      ],
    ]);
    const [first] = mesh.quads[0].vertices();
    expect(first.texture).toEqual([0.5, 0]);
    expect(first.textureLimit).toEqual([0.5, 0, 1, 0.25]);
    expect(mesh.quads[0].vertices()[1].texture).toEqual([1, 0.25]);
  });

  it("turns a bogey on the X axis a quarter around its block", () => {
    const mesh = bogeyMesh(
      "create:small_bogey",
      { axis: "x" },
      resources({ "create:block/track/bogey/bogey_wheel": TRIANGLE }),
    );
    const [front] = corners(mesh);
    expect(front[0][0]).toBeCloseTo(1.5);
    expect(front[0][2]).toBeCloseTo(0.5);
  });

  it("draws nothing for a part the jars do not have", () => {
    expect(
      bogeyMesh("create:large_bogey", { axis: "z" }, resources({})).isEmpty(),
    ).toBe(true);
    expect(
      bogeyMesh("create:shaft", { axis: "z" }, resources({})).isEmpty(),
    ).toBe(true);
  });
});
