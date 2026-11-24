import { act, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, test, vi } from "vitest";
import type { ScreenshotRow } from "@/lib/screenshots";
import { showFailure } from "@/components/toasts/show";
import { deferred, fails, type Args } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { useScreenshots } from "./use-screenshots";

vi.mock("@/components/toasts/show", () => ({ showFailure: vi.fn() }));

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
  test("lists the screenshots of the instance", async () => {
    const { result, backend } = await start({});

    expect(result.current.failed).toBe(false);
    expect(backend.argsOf("screenshots_list")).toEqual([{ instance: "first" }]);
  });

  test("says that the list failed, and lists again on retry", async () => {
    const { result, backend } = renderHookWith(
      () => useScreenshots("first", true, false),
      { screenshots_list: fails(IN_USE) },
    );
    await waitFor(() => expect(result.current.failed).toBe(true));
    expect(result.current.rows).toBeNull();

    backend.answer("screenshots_list", SHOTS);
    act(() => result.current.retry());

    expect(result.current.failed).toBe(false);
    await waitFor(() => expect(result.current.rows).toEqual(SHOTS));
  });

  test("forgets the screenshots of the instance it left", async () => {
    const other = deferred<ScreenshotRow[]>();
    const shown = { instance: "first" };
    const { result, rerender } = renderHookWith(
      () => useScreenshots(shown.instance, true, false),
      {
        screenshots_list: ({ instance }: Args) =>
          instance === "first" ? SHOTS : other.promise,
      },
    );
    await waitFor(() => expect(result.current.rows).toEqual(SHOTS));

    shown.instance = "second";
    rerender();

    expect(result.current.rows).toBeNull();
    await act(async () => other.resolve([SHOTS[1]]));
    expect(result.current.rows).toEqual([SHOTS[1]]);
  });

  test("lists again when the game stops, not when it starts", async () => {
    const game = { playing: false };
    const { result, rerender, backend } = renderHookWith(
      () => useScreenshots("first", true, game.playing),
      { screenshots_list: SHOTS },
    );
    await waitFor(() => expect(result.current.rows).toEqual(SHOTS));

    game.playing = true;
    rerender();
    expect(backend.argsOf("screenshots_list")).toHaveLength(1);

    backend.answer("screenshots_list", [SHOTS[0]]);
    game.playing = false;
    rerender();

    await waitFor(() => expect(result.current.rows).toEqual([SHOTS[0]]));
    expect(backend.argsOf("screenshots_list")).toHaveLength(2);
  });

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
