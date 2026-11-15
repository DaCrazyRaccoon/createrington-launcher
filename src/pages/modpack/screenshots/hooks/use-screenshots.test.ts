import { act, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, test, vi } from "vitest";
import type { ScreenshotRow } from "@/lib/screenshots";
import { showFailure } from "@/lib/toasts";
import { fails } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { useScreenshots } from "./use-screenshots";

vi.mock("@/lib/toasts", () => ({ showFailure: vi.fn() }));

const IN_USE = { kind: "io", message: "The file is in use." };

function shotNamed(name: string): ScreenshotRow {
  return {
    thumbnailUrl: "",
    url: "",
    name,
    taken: null,
    modifiedAt: 0,
    bytes: 1,
    thumbnailMade: true,
  };
}

const SHOTS = [shotNamed("a.png"), shotNamed("b.png")];

async function start(commands: Record<string, unknown>) {
  const rendered = renderHookWith(() => useScreenshots("first", true, false), {
    screenshots_list: SHOTS,
    ...commands,
  });
  await waitFor(() => expect(rendered.result.current.rows).toEqual(SHOTS));
  return rendered;
}

beforeEach(() => {
  vi.mocked(showFailure).mockReset();
});

describe("useScreenshots", () => {
  test("takes a deleted screenshot off the list", async () => {
    const { result } = await start({ screenshot_delete: null });

    let done = false;
    await act(async () => {
      done = await result.current.remove("a.png");
    });

    expect(done).toBe(true);
    expect(result.current.rows).toEqual([SHOTS[1]]);
    expect(showFailure).not.toHaveBeenCalled();
  });

  test("says why a screenshot could not be deleted", async () => {
    const { result } = await start({ screenshot_delete: fails(IN_USE) });

    let done = true;
    await act(async () => {
      done = await result.current.remove("a.png");
    });

    expect(done).toBe(false);
    expect(result.current.rows).toEqual(SHOTS);
    expect(showFailure).toHaveBeenCalledWith(IN_USE);
  });

  test("says why a screenshot could not be copied", async () => {
    const { result } = await start({ screenshot_copy: fails(IN_USE) });

    let done = true;
    await act(async () => {
      done = await result.current.copy("a.png");
    });

    expect(done).toBe(false);
    expect(showFailure).toHaveBeenCalledWith(IN_USE);
  });
});
