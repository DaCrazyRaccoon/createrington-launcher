import { act, waitFor } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { WorldRow } from "@/lib/saves";
import { fails } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { useSaves } from "./use-saves";

const WORLD = { folder: "New World", name: "New World" } as unknown as WorldRow;
const UNREADABLE = { kind: "io", message: "The folder could not be read." };

function start(commands: Record<string, unknown>) {
  return renderHookWith(() => useSaves("first", true, false), {
    saves_list: [WORLD],
    saves_backups: [],
    ...commands,
  });
}

describe("useSaves", () => {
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
});
