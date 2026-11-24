import { act } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import type { Scene } from "@/lib/schematic/scene";
import { renderHookWith } from "@/test/render";
import { useSchematicPlayback } from "./use-schematic-playback";

const LENGTH_SECONDS = 2;
const FRAME_MS = 16;

interface Stage {
  ready?: boolean;
  orbiting?: boolean;
  layerStep?: number | null;
}

function renderPlayback(stage: Stage = {}) {
  const animate = vi.fn(() => Promise.resolve());
  const settle = vi.fn(() => Promise.resolve());
  const redraw = vi.fn();
  const setDrift = vi.fn();
  const scene = {
    animate,
    settle,
    duration: () => LENGTH_SECONDS,
    standingOf: () => ({ layer: 3, layers: 8, built: 0, total: 0 }),
    layerStep: () => stage.layerStep ?? null,
  } as unknown as Scene;
  const given = {
    ready: stage.ready ?? true,
    orbiting: stage.orbiting ?? true,
  };
  const rendered = renderHookWith(() =>
    useSchematicPlayback({
      scene: { current: scene },
      ready: given.ready,
      orbiting: given.orbiting,
      redraw,
      setDrift,
    }),
  );
  return {
    playback: () => rendered.result.current,
    animate,
    settle,
    setDrift,
    become(next: Partial<typeof given>) {
      Object.assign(given, next);
      rendered.rerender();
    },
  };
}

function frames(count: number) {
  act(() => vi.advanceTimersByTime(count * FRAME_MS));
}

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
});

describe("useSchematicPlayback, playing", () => {
  test("rests at the end until it is played, and then starts over", () => {
    const { playback, animate } = renderPlayback();
    expect(playback().playing).toBe(false);
    expect(playback().progressNow()).toBe(1);

    act(() => playback().toggle());

    expect(playback().playing).toBe(true);
    expect(animate).toHaveBeenLastCalledWith("layers", 0);
    expect(playback().progressNow()).toBe(0);
  });

  test("moves on by the time that passed, at the speed that is chosen", () => {
    const { playback } = renderPlayback();
    act(() => playback().toggle());

    frames(25);
    const atOnce = playback().progressNow();
    expect(atOnce).toBeGreaterThan(0.15);
    expect(atOnce).toBeLessThan(0.25);

    act(() => playback().nextSpeed());
    frames(25);

    expect(playback().progressNow() - atOnce).toBeGreaterThan(0.3);
    expect(playback().progressNow() - atOnce).toBeLessThan(0.5);
  });

  test("stops at the end and lets the scene settle", () => {
    const { playback, settle } = renderPlayback();
    act(() => playback().toggle());

    frames(200);

    expect(playback().playing).toBe(false);
    expect(playback().progressNow()).toBe(1);
    expect(settle).toHaveBeenCalledTimes(1);
  });

  test("starts over at the end while it loops", () => {
    const { playback, settle } = renderPlayback();
    act(() => playback().toggleLoop());
    act(() => playback().toggle());

    frames(200);

    expect(playback().loop).toBe(true);
    expect(playback().playing).toBe(true);
    expect(playback().progressNow()).toBeLessThan(1);
    expect(settle).not.toHaveBeenCalled();
  });

  test("pauses where it is and plays on from there", () => {
    const { playback } = renderPlayback();
    act(() => playback().toggle());
    frames(25);

    act(() => playback().toggle());
    const paused = playback().progressNow();
    frames(25);
    expect(playback().progressNow()).toBe(paused);

    act(() => playback().toggle());
    frames(25);
    expect(playback().progressNow()).toBeGreaterThan(paused);
  });

  test("plays another animation from its start", () => {
    const { playback, animate } = renderPlayback();

    act(() => playback().choose("sun"));

    expect(playback().kind).toBe("sun");
    expect(playback().playing).toBe(true);
    expect(animate).toHaveBeenLastCalledWith("sun", 0);
  });
});

describe("useSchematicPlayback, by hand", () => {
  test("goes where it is dragged, within the animation, and stays there", () => {
    const { playback, animate, settle } = renderPlayback();
    act(() => playback().toggle());

    act(() => playback().scrub(0.4));
    expect(playback().playing).toBe(false);
    expect(animate).toHaveBeenLastCalledWith("layers", 0.4);

    act(() => playback().scrub(-3));
    expect(playback().progressNow()).toBe(0);
    expect(settle).not.toHaveBeenCalled();

    act(() => playback().scrub(7));
    expect(playback().progressNow()).toBe(1);
    expect(settle).toHaveBeenCalledTimes(1);
  });

  test("steps to the layer the scene names, and by a twentieth where it names none", () => {
    const named = renderPlayback({ layerStep: 0.625 });
    act(() => named.playback().scrub(0.5));
    act(() => named.playback().stepLayer(1));
    expect(named.playback().progressNow()).toBe(0.625);

    const unnamed = renderPlayback();
    act(() => unnamed.playback().scrub(0.5));
    act(() => unnamed.playback().stepLayer(-1));
    expect(unnamed.playback().progressNow()).toBeCloseTo(0.45, 10);
  });

  test("tells its listeners each time the place changes, until they let go", () => {
    const { playback } = renderPlayback();
    const told = vi.fn();
    const stop = playback().onProgress(told);

    act(() => playback().scrub(0.2));
    act(() => playback().scrub(0.3));
    expect(told).toHaveBeenCalledTimes(2);

    stop();
    act(() => playback().scrub(0.4));
    expect(told).toHaveBeenCalledTimes(2);
  });

  test("goes through the four speeds and back to the first", () => {
    const { playback } = renderPlayback();
    const seen = [playback().speed];

    for (let press = 0; press < 4; press++) {
      act(() => playback().nextSpeed());
      seen.push(playback().speed);
    }

    expect(seen).toEqual([1, 2, 4, 0.5, 1]);
  });

  test("labels a place only once the scene is ready", () => {
    const { playback, become } = renderPlayback({ ready: false });
    expect(playback().labelAt(0.5)).toBe("");

    become({ ready: true });

    expect(playback().labelAt(0.5)).toBe("Layer 3 / 8");
  });
});

describe("useSchematicPlayback, the drifting camera", () => {
  test("drifts only while it plays around a schematic with the cinematic view on", () => {
    const { playback, setDrift, become } = renderPlayback();
    expect(setDrift).toHaveBeenLastCalledWith(0);

    act(() => playback().toggle());
    expect(setDrift).toHaveBeenLastCalledWith(0.16);

    act(() => playback().toggleCinematic());
    expect(setDrift).toHaveBeenLastCalledWith(0);

    act(() => playback().toggleCinematic());
    expect(setDrift).toHaveBeenLastCalledWith(0.16);

    become({ orbiting: false });
    expect(setDrift).toHaveBeenLastCalledWith(0);
  });
});
