import { act, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, test, vi } from "vitest";
import { showFailure } from "@/components/toasts/show";
import type { SchematicBlock } from "@/lib/schematics";
import { deferred, fails, type Args, type Commands } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { useBlockCatalog } from "./use-block-catalog";

vi.mock("@/components/toasts/show", () => ({ showFailure: vi.fn() }));

const BLOCKS: SchematicBlock[] = [
  { id: "minecraft:oak_planks", name: "Oak Planks", modName: "Minecraft" },
  { id: "create:cogwheel", name: null, modName: "Create" },
];

const UNREADABLE = { kind: "io", message: "The mods could not be read." };

function renderCatalog(instance: string, commands: Commands, wanted = true) {
  const given = { instance, wanted };
  const rendered = renderHookWith(
    () => useBlockCatalog(given.instance, given.wanted),
    commands,
  );
  return {
    ...rendered,
    become(next: Partial<typeof given>) {
      Object.assign(given, next);
      rendered.rerender();
    },
  };
}

beforeEach(() => {
  vi.mocked(showFailure).mockReset();
});

describe("useBlockCatalog, the blocks", () => {
  test("reads the blocks of the instance only once they are wanted", async () => {
    const { result, backend, become } = renderCatalog(
      "wanted-later",
      { schematic_blocks: BLOCKS },
      false,
    );
    await act(async () => undefined);
    expect(result.current.blocks).toBeNull();
    expect(backend.argsOf("schematic_blocks")).toEqual([]);

    become({ wanted: true });

    await waitFor(() => expect(result.current.blocks).toEqual(BLOCKS));
    expect(backend.argsOf("schematic_blocks")).toEqual([
      { instance: "wanted-later" },
    ]);
  });

  test("reads the blocks of an instance once for every viewer that opens", async () => {
    const first = renderCatalog("read-once", { schematic_blocks: BLOCKS });
    await waitFor(() => expect(first.result.current.blocks).toEqual(BLOCKS));
    first.unmount();

    const second = renderCatalog("read-once", {});

    await waitFor(() => expect(second.result.current.blocks).toEqual(BLOCKS));
    expect(second.backend.argsOf("schematic_blocks")).toEqual([]);
  });

  test("says why the blocks could not be read and reads them again the next time", async () => {
    const failed = renderCatalog("fails-first", {
      schematic_blocks: fails(UNREADABLE),
    });
    await waitFor(() => expect(showFailure).toHaveBeenCalledWith(UNREADABLE));
    expect(failed.result.current.blocks).toBeNull();
    failed.unmount();

    const again = renderCatalog("fails-first", { schematic_blocks: BLOCKS });

    await waitFor(() => expect(again.result.current.blocks).toEqual(BLOCKS));
  });

  test("shows no blocks of the instance it left", async () => {
    const other = deferred<SchematicBlock[]>();
    const { result, become } = renderCatalog("left", {
      schematic_blocks: ({ instance }: Args) =>
        instance === "left" ? BLOCKS : other.promise,
    });
    await waitFor(() => expect(result.current.blocks).toEqual(BLOCKS));

    become({ instance: "entered" });
    expect(result.current.blocks).toBeNull();

    await act(async () => other.resolve([BLOCKS[1]]));
    expect(result.current.blocks).toEqual([BLOCKS[1]]);
  });
});

describe("useBlockCatalog, the icons", () => {
  test("asks for each icon once and notes the blocks that have none", async () => {
    const { result, backend } = renderCatalog("icons", {
      schematic_blocks: BLOCKS,
      schematic_block_icons: { "minecraft:oak_planks": "oak.png" },
    });

    act(() =>
      result.current.askIcons(["minecraft:oak_planks", "create:cogwheel"]),
    );
    await waitFor(() =>
      expect(result.current.icons).toEqual({
        "minecraft:oak_planks": "oak.png",
        "create:cogwheel": null,
      }),
    );

    act(() => result.current.askIcons(["create:cogwheel", "minecraft:stone"]));
    await waitFor(() =>
      expect(result.current.icons["minecraft:stone"]).toBeNull(),
    );

    expect(backend.argsOf("schematic_block_icons")).toEqual([
      {
        instance: "icons",
        blocks: ["minecraft:oak_planks", "create:cogwheel"],
      },
      { instance: "icons", blocks: ["minecraft:stone"] },
    ]);
  });

  test("asks for many icons two hundred at a time", async () => {
    const ids = Array.from({ length: 450 }, (_, index) => `mod:block_${index}`);
    const { result, backend } = renderCatalog("many-icons", {
      schematic_blocks: BLOCKS,
      schematic_block_icons: {},
    });

    act(() => result.current.askIcons(ids));

    await waitFor(() =>
      expect(Object.keys(result.current.icons)).toHaveLength(450),
    );
    expect(
      backend
        .argsOf("schematic_block_icons")
        .map(({ blocks }) => (blocks as string[]).length),
    ).toEqual([200, 200, 50]);
  });

  test("asks again for icons whose answer failed", async () => {
    const { result, backend } = renderCatalog("icons-fail", {
      schematic_blocks: BLOCKS,
      schematic_block_icons: fails(UNREADABLE),
    });
    act(() => result.current.askIcons(["create:cogwheel"]));
    await waitFor(() =>
      expect(backend.argsOf("schematic_block_icons")).toHaveLength(1),
    );
    await act(async () => undefined);
    expect(result.current.icons).toEqual({});

    backend.answer("schematic_block_icons", { "create:cogwheel": "cog.png" });
    act(() => result.current.askIcons(["create:cogwheel"]));

    await waitFor(() =>
      expect(result.current.icons).toEqual({ "create:cogwheel": "cog.png" }),
    );
  });
});
