import { act, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, test, vi } from "vitest";
import type { WorldRow } from "@/lib/saves";
import { deferred, fails, type Args } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { showFailure } from "@/components/toasts/show";
import { useSaves } from "./use-saves";

vi.mock("@/components/toasts/show", () => ({ showFailure: vi.fn() }));

const WORLD = { folder: "New World", name: "New World" } as unknown as WorldRow;
const OTHER = { folder: "Other", name: "Other" } as unknown as WorldRow;
const KEPT = { folder: "New World (1)", name: "New World (replaced)" };
const UNREADABLE = { kind: "io", message: "The folder could not be read." };
const BACKUP = "2026-11-27_10-00-00_New World.zip";

function start(commands: Record<string, unknown>) {
  return renderHookWith(() => useSaves("first", true, false), {
    saves_list: [WORLD],
    saves_backups: [],
    ...commands,
  });
}

describe("useSaves", () => {
  beforeEach(() => vi.mocked(showFailure).mockClear());

  test("adds the sizes once they are measured", async () => {
    const { result } = start({ saves_sizes: { "New World": 4096 } });

    await waitFor(() =>
      expect(result.current.sizes).toEqual({ "New World": 4096 }),
    );

    expect(result.current.worlds).toEqual([WORLD]);
    expect(result.current.failed).toBe(false);
  });

  test("keeps the worlds when their sizes cannot be measured", async () => {
    const { result, backend } = start({ saves_sizes: fails(UNREADABLE) });

    await waitFor(() => expect(result.current.worlds).toEqual([WORLD]));
    await waitFor(() => expect(backend.argsOf("saves_sizes")).toHaveLength(1));
    await act(async () => undefined);

    expect(result.current.worlds).toEqual([WORLD]);
    expect(result.current.failed).toBe(false);
    expect(result.current.sizes).toBeNull();
  });

  test("shows the failure when the worlds cannot be listed", async () => {
    const { result } = start({ saves_list: fails(UNREADABLE) });

    await waitFor(() => expect(result.current.failed).toBe(true));

    expect(result.current.worlds).toBeNull();
  });

  test("lists again on retry", async () => {
    const { result, backend } = start({ saves_list: fails(UNREADABLE) });
    await waitFor(() => expect(result.current.failed).toBe(true));

    backend.answer("saves_list", [WORLD]);
    backend.answer("saves_sizes", { "New World": 4096 });
    act(() => result.current.retry());

    expect(result.current.failed).toBe(false);
    await waitFor(() => expect(result.current.worlds).toEqual([WORLD]));
    await waitFor(() =>
      expect(result.current.sizes).toEqual({ "New World": 4096 }),
    );
  });

  test("forgets the worlds and sizes of the instance it left", async () => {
    const other = deferred<WorldRow[]>();
    const shown = { instance: "first" };
    const { result, rerender, backend } = renderHookWith(
      () => useSaves(shown.instance, true, false),
      {
        saves_list: ({ instance }: Args) =>
          instance === "first" ? [WORLD] : other.promise,
        saves_backups: [],
        saves_sizes: ({ instance }: Args) =>
          instance === "first" ? { "New World": 4096 } : { Other: 1 },
      },
    );
    await waitFor(() =>
      expect(result.current.sizes).toEqual({ "New World": 4096 }),
    );

    shown.instance = "second";
    rerender();

    expect(result.current.worlds).toBeNull();
    expect(result.current.backups).toBeNull();
    expect(result.current.sizes).toBeNull();
    expect(backend.argsOf("saves_sizes")).toEqual([{ instance: "first" }]);

    await act(async () => other.resolve([OTHER]));
    expect(result.current.worlds).toEqual([OTHER]);
    await waitFor(() => expect(result.current.sizes).toEqual({ Other: 1 }));
  });

  test("measures the worlds once for each list", async () => {
    const { result, backend } = start({ saves_sizes: { "New World": 4096 } });
    await waitFor(() =>
      expect(result.current.sizes).toEqual({ "New World": 4096 }),
    );
    expect(backend.argsOf("saves_sizes")).toHaveLength(1);

    act(() => {
      window.dispatchEvent(new Event("focus"));
    });

    await waitFor(() => expect(backend.argsOf("saves_sizes")).toHaveLength(2));
    expect(backend.argsOf("saves_list")).toHaveLength(2);
  });

  test("says where the replaced world is kept when the recycle bin did not take it", async () => {
    const stays =
      "The world that was replaced could not be moved to the recycle bin. It is kept in the saves folder as New World (1).";
    const { result, backend } = start({
      saves_sizes: {},
      save_restore: { folder: "New World", replacedStays: stays },
    });
    await waitFor(() => expect(result.current.worlds).toEqual([WORLD]));
    backend.answer("saves_list", [WORLD, KEPT]);

    let restored = false;
    await act(async () => {
      restored = await result.current.restore(BACKUP, "replace");
    });

    expect(restored).toBe(true);
    expect(backend.argsOf("save_restore")).toEqual([
      { instance: "first", file: BACKUP, how: "replace" },
    ]);
    expect(showFailure).toHaveBeenCalledExactlyOnceWith(stays);
    await waitFor(() => expect(result.current.worlds).toEqual([WORLD, KEPT]));
  });

  test("says nothing after a restore whose replaced world went to the recycle bin", async () => {
    const { result } = start({
      saves_sizes: {},
      save_restore: { folder: "New World" },
    });
    await waitFor(() => expect(result.current.worlds).toEqual([WORLD]));

    let restored = false;
    await act(async () => {
      restored = await result.current.restore(BACKUP, "replace");
    });

    expect(restored).toBe(true);
    expect(showFailure).not.toHaveBeenCalled();
  });

  test("is refreshing until the list it asked for is there", async () => {
    const { result, backend } = start({ saves_sizes: {} });
    await waitFor(() => expect(result.current.worlds).toEqual([WORLD]));
    const again = deferred<WorldRow[]>();
    backend.answer("saves_list", () => again.promise);

    act(() => result.current.refresh());
    expect(result.current.refreshing).toBe(true);
    act(() => result.current.refresh());
    expect(backend.argsOf("saves_list")).toHaveLength(2);

    await act(async () => again.resolve([WORLD, OTHER]));

    expect(result.current.refreshing).toBe(false);
    expect(result.current.worlds).toEqual([WORLD, OTHER]);
  });
});
