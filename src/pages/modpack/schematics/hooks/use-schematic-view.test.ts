import { act, waitFor } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { SchematicViewRow, Swaps } from "@/lib/schematics";
import { deferred, fails, type Args, type Commands } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { useSchematicView } from "./use-schematic-view";

function viewOf(key: string): SchematicViewRow {
  return { key } as unknown as SchematicViewRow;
}

const HOUSE = viewOf("house");
const TOWER = viewOf("tower");
const OAK: Swaps = { "minecraft:spruce_planks": "minecraft:oak_planks" };

function renderView(commands: Commands) {
  const given: { file: string; swaps: Swaps } = {
    file: "house.nbt",
    swaps: {},
  };
  const rendered = renderHookWith(
    () => useSchematicView("pack", given.file, given.swaps),
    commands,
  );
  return {
    ...rendered,
    show(next: Partial<typeof given>) {
      Object.assign(given, next);
      rendered.rerender();
    },
  };
}

describe("useSchematicView", () => {
  test("asks for the view of the file as the instance holds it", async () => {
    const { result, backend } = renderView({ schematic_view: HOUSE });

    expect(result.current).toEqual({
      view: null,
      failure: null,
      swapping: false,
    });
    await waitFor(() => expect(result.current.view).toEqual(HOUSE));

    expect(backend.argsOf("schematic_view")).toEqual([
      { instance: "pack", file: "house.nbt", swaps: {} },
    ]);
  });

  test("says in the words Rust gave why a schematic cannot be shown, else in its own", async () => {
    const { result, backend, show } = renderView({
      schematic_view: fails({ kind: "nbt", message: "Not a schematic." }),
    });
    await waitFor(() =>
      expect(result.current.failure).toBe("Not a schematic."),
    );
    expect(result.current.view).toBeNull();

    backend.answer("schematic_view", () => Promise.reject(new Error("x")));
    show({ file: "tower.nbt" });

    await waitFor(() =>
      expect(result.current.failure).toBe("The schematic could not be shown."),
    );
  });

  test("keeps the view on screen while the swapped one is being built", async () => {
    const swapped = deferred<SchematicViewRow>();
    const { result, backend, show } = renderView({ schematic_view: HOUSE });
    await waitFor(() => expect(result.current.view).toEqual(HOUSE));

    backend.answer("schematic_view", () => swapped.promise);
    show({ swaps: OAK });

    expect(result.current).toEqual({
      view: HOUSE,
      failure: null,
      swapping: true,
    });
    await waitFor(() =>
      expect(backend.argsOf("schematic_view")[1]).toEqual({
        instance: "pack",
        file: "house.nbt",
        swaps: OAK,
      }),
    );

    await act(async () => swapped.resolve(TOWER));

    expect(result.current).toEqual({
      view: TOWER,
      failure: null,
      swapping: false,
    });
  });

  test("asks once for the same swaps, in whatever order they were made", async () => {
    const { result, backend, show } = renderView({ schematic_view: HOUSE });
    show({ swaps: { "a:one": "a:two", "b:one": "b:two" } });
    await waitFor(() =>
      expect(backend.argsOf("schematic_view")).toHaveLength(2),
    );
    await waitFor(() => expect(result.current.view).toEqual(HOUSE));

    show({ swaps: { "b:one": "b:two", "a:one": "a:two" } });
    await act(async () => undefined);

    expect(result.current.swapping).toBe(false);
    expect(backend.argsOf("schematic_view")).toHaveLength(2);
  });

  test("shows nothing of the schematic it left, also when that one answers late", async () => {
    const slow = deferred<SchematicViewRow>();
    const { result, show } = renderView({
      schematic_view: ({ file }: Args) =>
        file === "house.nbt" ? slow.promise : TOWER,
    });

    show({ file: "tower.nbt" });
    await waitFor(() => expect(result.current.view).toEqual(TOWER));

    await act(async () => slow.resolve(HOUSE));
    expect(result.current.view).toEqual(TOWER);

    show({ file: "house.nbt" });
    expect(result.current.view).toBeNull();
  });
});
