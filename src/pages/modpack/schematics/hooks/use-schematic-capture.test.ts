import { act, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import { showFailure, showSaved } from "@/components/toasts/show";
import type { Camera } from "@/lib/schematic/camera";
import type { Scene } from "@/lib/schematic/scene";
import { fails, type Commands } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { useSchematicCapture, type LastDraw } from "./use-schematic-capture";

vi.mock("@/components/toasts/show", () => ({
  showFailure: vi.fn(),
  showSaved: vi.fn(),
}));

const CAMERA = { yaw: 1 } as unknown as Camera;
const SAVED_AS = "house 2026-11-24_20.00.00.png";

interface Stage {
  drawn?: boolean;
  onOpenScreenshots?: () => void;
}

function renderCapture(commands: Commands, stage: Stage = {}) {
  const draw = vi.fn();
  const redraw = vi.fn();
  const canvas = {
    width: 640,
    height: 360,
    toDataURL: () => "data:image/png;base64,AAAA",
  } as unknown as HTMLCanvasElement;
  const lastDraw: LastDraw | null =
    stage.drawn === false ? null : { camera: CAMERA, floor: true };
  const rendered = renderHookWith(
    () =>
      useSchematicCapture({
        canvas: { current: canvas },
        scene: { current: { draw } as unknown as Scene },
        lastDraw: { current: lastDraw },
        redraw,
        instance: "pack",
        name: "house",
        onOpenScreenshots: stage.onOpenScreenshots,
      }),
    commands,
  );
  return { ...rendered, draw, redraw };
}

beforeEach(() => {
  vi.mocked(showFailure).mockReset();
  vi.mocked(showSaved).mockReset();
});

afterEach(() => {
  vi.useRealTimers();
});

describe("useSchematicCapture", () => {
  test("draws the last view without its helpers, saves it and puts the helpers back", async () => {
    const { result, backend, draw, redraw } = renderCapture({
      screenshot_save: SAVED_AS,
    });

    act(() => result.current.capture());

    expect(draw).toHaveBeenCalledWith(CAMERA, 640, 360, true, true);
    expect(redraw).toHaveBeenCalledTimes(1);
    await waitFor(() => expect(result.current.shot).toBe(true));
    expect(backend.argsOf("screenshot_save")).toEqual([
      {
        instance: "pack",
        name: expect.stringMatching(
          /^house \d{4}-\d{2}-\d{2}_\d{2}\.\d{2}\.\d{2}$/,
        ),
        image: "AAAA",
      },
    ]);
  });

  test("tells the player where the picture went, with a way there when the page is shown", async () => {
    const onOpenScreenshots = vi.fn();
    const linked = renderCapture(
      { screenshot_save: SAVED_AS },
      { onOpenScreenshots },
    );
    act(() => linked.result.current.capture());
    await waitFor(() =>
      expect(showSaved).toHaveBeenCalledWith("Saved to Screenshots", SAVED_AS, {
        label: "Show",
        onClick: onOpenScreenshots,
      }),
    );
    linked.unmount();

    vi.mocked(showSaved).mockReset();
    const plain = renderCapture({ screenshot_save: SAVED_AS });
    act(() => plain.result.current.capture());
    await waitFor(() =>
      expect(showSaved).toHaveBeenCalledWith(
        "Saved to Screenshots",
        SAVED_AS,
        undefined,
      ),
    );
  });

  test("marks the capture as taken for a second and a half", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    const { result } = renderCapture({ screenshot_save: SAVED_AS });

    act(() => result.current.capture());
    for (let round = 0; round < 5 && !result.current.shot; round++) {
      await act(() => Promise.resolve());
    }
    expect(result.current.shot).toBe(true);

    act(() => vi.advanceTimersByTime(1499));
    expect(result.current.shot).toBe(true);
    act(() => vi.advanceTimersByTime(1));
    expect(result.current.shot).toBe(false);
  });

  test("says why a picture could not be saved", async () => {
    const full = { kind: "io", message: "The disk is full." };
    const { result } = renderCapture({ screenshot_save: fails(full) });

    act(() => result.current.capture());

    await waitFor(() => expect(showFailure).toHaveBeenCalledWith(full));
    expect(result.current.shot).toBe(false);
    expect(showSaved).not.toHaveBeenCalled();
  });

  test("takes no picture before anything was drawn", async () => {
    const { result, backend, draw } = renderCapture({}, { drawn: false });

    act(() => result.current.capture());
    await act(async () => undefined);

    expect(draw).not.toHaveBeenCalled();
    expect(backend.argsOf("screenshot_save")).toEqual([]);
  });
});
