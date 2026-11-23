import { describe, expect, it, vi } from "vitest";
import {
  BlockDefinition,
  BlockModel,
  Cull,
  SpecialRenderers,
} from "deepslate/render";
import { BlockState, Identifier } from "deepslate/core";
import {
  drawnName,
  installParts,
  meshPieces,
  objVariantsMesh,
  partsMesh,
  partsTag,
  shiftOf,
  swapTextures,
  textureSwaps,
  type MeshPiece,
  type MeshResources,
} from "./parts";

const TRIANGLE: MeshPiece[] = [
  {
    texture: "create:block/bogey/wheel",
    corners: new Float32Array([0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 0, 1, 0, 1, 0]),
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

function resources(models: Record<string, MeshPiece[]>): MeshResources {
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

  it("builds an OBJ model once and gives each part a copy of its own", () => {
    const pieces: MeshPiece[] = TRIANGLE.map((piece) => ({ ...piece }));
    const uv = vi.fn((): [number, number, number, number] => [0.5, 0, 1, 0.25]);
    const shared = {
      ...resources({ "create:block/track/bogey/bogey_wheel": pieces }),
      getTextureUV: uv,
    };
    const part = (x: number) => ({
      model: "create:block/track/bogey/bogey_wheel",
      transform: moved(x, 0, 0),
    });
    const first = partsMesh([part(1)], shared);
    const second = partsMesh([part(5)], shared);
    expect(uv).toHaveBeenCalledTimes(1);
    expect(corners(first)[0][0]).toEqual([1, 0, 0]);
    expect(corners(second)[0][0]).toEqual([5, 0, 0]);
    expect(second.quads[0].v1).not.toBe(first.quads[0].v1);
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

describe("objVariantsMesh", () => {
  const boiler = BlockDefinition.fromJson({
    variants: {
      "axis=x": { model: "railways:block/boiler_x", y: 90 },
      "axis=z": { model: "railways:block/boiler_z" },
      "axis=y": { model: "railways:block/plain" },
    },
  });
  const shared: MeshResources = {
    ...resources({
      "railways:block/boiler_x": TRIANGLE,
      "railways:block/boiler_z": TRIANGLE,
    }),
    getBlockDefinition: (id: Identifier) =>
      id.toString() === "railways:boiler" ? boiler : null,
  };
  const state = (axis: string) =>
    new BlockState(Identifier.parse("railways:boiler"), { axis });

  it("draws a block's OBJ model turned the way its variant turns it", () => {
    expect(corners(objVariantsMesh(state("z"), shared))[0][1]).toEqual([
      0, 1, 1,
    ]);
    const [, turned] = corners(objVariantsMesh(state("x"), shared))[0];
    expect(turned[0]).toBeCloseTo(0);
    expect(turned[1]).toBeCloseTo(1);
    expect(turned[2]).toBeCloseTo(0);
  });

  it("draws nothing for a variant whose model is not OBJ or a block without a blockstate", () => {
    expect(objVariantsMesh(state("y"), shared).isEmpty()).toBe(true);
    expect(
      objVariantsMesh(
        new BlockState(Identifier.parse("minecraft:stone"), {}),
        shared,
      ).isEmpty(),
    ).toBe(true);
  });
});

describe("meshPieces", () => {
  it("reads each group's stretch of the mesh data without a copy", () => {
    const data = new Float32Array([1, 2, 3, 4, 5, 6, 7]).buffer;
    const pieces = meshPieces(
      {
        "a:frame": [
          { texture: "a:body", start: 0, count: 2 },
          { texture: "a:trim", start: 2, count: 3 },
        ],
        "b:wheel": [{ texture: "b:wheel", start: 5, count: 2 }],
      },
      data,
    );
    const frame = pieces.get("a:frame") ?? [];
    expect(frame.map((piece) => piece.texture)).toEqual(["a:body", "a:trim"]);
    expect([...frame[1].corners]).toEqual([3, 4, 5]);
    expect([...(pieces.get("b:wheel")?.[0].corners ?? [])]).toEqual([6, 7]);
    expect(frame[0].corners.buffer).toBe(data);
  });

  it("has no numbers for a view without mesh data", () => {
    expect(meshPieces({}, null).size).toBe(0);
  });
});

describe("partsTag", () => {
  it("tags only a block with parts", () => {
    const block = {
      name: "create:small_bogey",
      properties: {},
      materials: {},
      swappedTextures: {},
      shift: null,
      partsOnly: false,
      listedAs: null,
    };
    expect(partsTag({ ...block, parts: [] })).toBeUndefined();
    expect(
      partsTag({
        ...block,
        parts: [{ model: "create:block/shaft", transform: moved(0, 0, 0) }],
      }),
    ).toBeDefined();
  });
});

describe("installParts", () => {
  it("adds a tagged block's parts to what deepslate's special renderers draw", () => {
    const deepslates = SpecialRenderers.getBlockMesh;
    const renderers = SpecialRenderers as { getBlockMesh: typeof deepslates };
    installParts();
    try {
      const wheel = "create:block/track/bogey/bogey_wheel";
      const tag = partsTag({
        name: "create:small_bogey",
        properties: {},
        materials: {},
        swappedTextures: {},
        shift: null,
        partsOnly: false,
        listedAs: null,
        parts: [{ model: wheel, transform: moved(2, 3, 4) }],
      });
      const bogey = new BlockState(Identifier.parse("create:small_bogey"), {});
      const all = resources({ [wheel]: TRIANGLE });
      const drawn = SpecialRenderers.getBlockMesh(bogey, tag, all, Cull.none());
      expect(corners(drawn)).toEqual([
        [
          [2, 3, 4],
          [2, 4, 5],
          [2, 4, 4],
          [2, 4, 4],
        ],
      ]);
      const plain = SpecialRenderers.getBlockMesh(
        bogey,
        undefined,
        all,
        Cull.none(),
      );
      expect(plain.quads).toHaveLength(0);
    } finally {
      renderers.getBlockMesh = deepslates;
    }
  });
});

describe("shiftOf", () => {
  it("moves only a block that is drawn out of its place", () => {
    const block = {
      name: "createmoregirder:iron_truss_strut",
      properties: {},
      materials: {},
      parts: [],
      swappedTextures: {},
      partsOnly: false,
      listedAs: null,
    };
    expect(shiftOf({ ...block, shift: null })).toBeNull();
    const shift = shiftOf({ ...block, shift: [0, -0.0625, 0] });
    expect([...(shift ?? [])].slice(12, 15)).toEqual([0, -0.0625, 0]);
  });
});

describe("drawnName", () => {
  it("names no blockstate for a block its parts draw all of", () => {
    const block = {
      name: "createmoregirder:brass_beam",
      properties: {},
      materials: {},
      parts: [],
      swappedTextures: {},
      shift: null,
      listedAs: null,
    };
    expect(drawnName({ ...block, partsOnly: false }, block.name)).toBe(
      "createmoregirder:brass_beam",
    );
    expect(drawnName({ ...block, partsOnly: true }, block.name)).toBe(
      "createmoregirder:brass_beam/parts",
    );
  });
});

describe("swapTextures", () => {
  const atlas: Record<string, [number, number, number, number]> = {
    "create:block/belt/brass_belt_casing": [0, 0, 0.25, 0.25],
    "create:block/belt/andesite_belt_casing": [0.5, 0.5, 0.75, 0.75],
    "create:block/gearbox": [0.25, 0, 0.5, 0.25],
  };
  const shared: MeshResources = {
    ...resources({}),
    getTextureUV: (id: Identifier) => atlas[id.toString()],
  };
  const casing = BlockModel.fromJson({
    textures: {
      side: "create:block/belt/brass_belt_casing",
      gear: "create:block/gearbox",
    },
    elements: [
      {
        from: [0, 0, 0],
        to: [16, 16, 16],
        faces: {
          up: { texture: "#side", uv: [4, 4, 8, 8] },
          down: { texture: "#gear" },
        },
      },
    ],
  });

  it("moves a face from the swapped texture onto the same spot of the other", () => {
    const mesh = casing.getMesh(shared, Cull.none());
    swapTextures(
      mesh,
      textureSwaps(
        {
          "create:block/belt/brass_belt_casing":
            "create:block/belt/andesite_belt_casing",
        },
        shared,
      ),
    );
    const [up, down] = mesh.quads.map((quad) => quad.vertices()[0]);
    expect(up.textureLimit).toEqual([0.5625, 0.5625, 0.625, 0.625]);
    for (const coordinate of up.texture ?? []) {
      expect(coordinate).toBeGreaterThanOrEqual(0.5625);
      expect(coordinate).toBeLessThanOrEqual(0.625);
    }
    expect(down.textureLimit).toEqual([0.25, 0, 0.5, 0.25]);
  });
});
