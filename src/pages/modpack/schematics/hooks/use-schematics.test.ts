import { act, waitFor } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { SchematicRow } from "@/lib/schematics";
import { deferred, fails, type Args } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { useSchematics } from "./use-schematics";

vi.mock("@/components/toasts/show", () => ({ showFailure: vi.fn() }));

const UNREADABLE = { kind: "io", message: "The folder could not be read." };

function schematicIn(file: string): SchematicRow {
  return {
    thumbnailUrl: null,
    file,
    name: file,
    bytes: 2048,
    modifiedAt: 0,
    size: [1, 1, 1],
    blocks: 1,
    damaged: false,
  };
}

const LISTED = [schematicIn("house.nbt"), schematicIn("tower.nbt")];

describe("useSchematics", () => {
  test("lists the schematics of the instance", async () => {
    const { result, backend } = renderHookWith(
      () => useSchematics("first", true, false),
      { schematics_list: LISTED },
    );

    await waitFor(() => expect(result.current.rows).toEqual(LISTED));

    expect(result.current.failed).toBe(false);
    expect(backend.argsOf("schematics_list")).toEqual([{ instance: "first" }]);
  });

  test("says that the list failed, and lists again on retry", async () => {
    const { result, backend } = renderHookWith(
      () => useSchematics("first", true, false),
      { schematics_list: fails(UNREADABLE) },
    );
    await waitFor(() => expect(result.current.failed).toBe(true));
    expect(result.current.rows).toBeNull();

    backend.answer("schematics_list", LISTED);
    act(() => result.current.retry());

    expect(result.current.failed).toBe(false);
    await waitFor(() => expect(result.current.rows).toEqual(LISTED));
  });

  test("forgets the schematics of the instance it left", async () => {
    const other = deferred<SchematicRow[]>();
    const shown = { instance: "first" };
    const { result, rerender } = renderHookWith(
      () => useSchematics(shown.instance, true, false),
      {
        schematics_list: ({ instance }: Args) =>
          instance === "first" ? LISTED : other.promise,
      },
    );
    await waitFor(() => expect(result.current.rows).toEqual(LISTED));

    shown.instance = "second";
    rerender();

    expect(result.current.rows).toBeNull();
    await act(async () => other.resolve([LISTED[1]]));
    expect(result.current.rows).toEqual([LISTED[1]]);
  });

  test("holds the new list once a reload is through", async () => {
    const { result, backend } = renderHookWith(
      () => useSchematics("first", true, false),
      { schematics_list: [LISTED[0]] },
    );
    await waitFor(() => expect(result.current.rows).toEqual([LISTED[0]]));

    backend.answer("schematics_list", LISTED);
    let reloaded = false;
    act(() => {
      void result.current.reload().then(() => {
        reloaded = true;
      });
    });

    await waitFor(() => expect(reloaded).toBe(true));
    expect(result.current.rows).toEqual(LISTED);
  });

  test("takes a deleted schematic off the list", async () => {
    const { result } = renderHookWith(
      () => useSchematics("first", true, false),
      { schematics_list: LISTED, schematic_delete: null },
    );
    await waitFor(() => expect(result.current.rows).toEqual(LISTED));

    await act(async () => {
      await result.current.remove("house.nbt");
    });

    expect(result.current.rows).toEqual([LISTED[1]]);
  });
});
