import { waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, test, vi } from "vitest";
import { renderThumbnail } from "@/lib/schematic/scene";
import type { SchematicRow } from "@/lib/schematics";
import { logError } from "@/lib/ui-log";
import { renderHookWith } from "@/test/render";
import {
  thumbnailKey,
  useSchematicThumbnails,
} from "./use-schematic-thumbnails";

vi.mock("@/lib/schematic/scene", () => ({ renderThumbnail: vi.fn() }));
vi.mock("@/lib/ui-log", async (original) => ({
  ...(await original<typeof import("@/lib/ui-log")>()),
  logError: vi.fn(),
}));

function rowOf(file: string): SchematicRow {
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

beforeEach(() => {
  vi.mocked(renderThumbnail).mockReset();
  vi.mocked(logError).mockReset();
});

describe("useSchematicThumbnails", () => {
  test("keeps the picture it drew", async () => {
    const rows = [rowOf("house.nbt")];
    vi.mocked(renderThumbnail).mockResolvedValue("data:image/png;base64,AAAA");
    const { result, backend } = renderHookWith(
      () => useSchematicThumbnails("first", rows),
      { schematic_view: {}, schematic_thumbnail_keep: null },
    );

    await waitFor(() =>
      expect(result.current.drawn.get(thumbnailKey("first", rows[0]))).toBe(
        "data:image/png;base64,AAAA",
      ),
    );

    await waitFor(() =>
      expect(backend.argsOf("schematic_thumbnail_keep")).toHaveLength(1),
    );
    expect(logError).not.toHaveBeenCalled();
  });

  test("writes a picture that could not be drawn into the log", async () => {
    const rows = [rowOf("broken.nbt")];
    const failure = new Error("no shader");
    vi.mocked(renderThumbnail).mockRejectedValue(failure);
    const { result } = renderHookWith(
      () => useSchematicThumbnails("first", rows),
      { schematic_view: {} },
    );

    await waitFor(() =>
      expect(result.current.drawn.has(thumbnailKey("first", rows[0]))).toBe(
        true,
      ),
    );

    expect(result.current.drawn.get(thumbnailKey("first", rows[0]))).toBeNull();
    expect(logError).toHaveBeenCalledWith(
      "warn",
      "schematic",
      failure,
      expect.stringContaining("Thumbnail of broken.nbt"),
    );
  });
});
