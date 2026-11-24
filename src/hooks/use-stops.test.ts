import { expect, test } from "vitest";
import { renderHookWith } from "@/test/render";
import { useStops } from "./use-stops";

function watch(running: boolean) {
  const game = { running };
  const { result, rerender } = renderHookWith(() => useStops(game.running));
  return {
    result,
    become: (next: boolean) => {
      game.running = next;
      rerender();
    },
  };
}

test("counts every time the game stops, and not when it starts", () => {
  const { result, become } = watch(false);
  expect(result.current).toBe(0);

  become(true);
  expect(result.current).toBe(0);

  become(false);
  expect(result.current).toBe(1);

  become(true);
  become(false);
  expect(result.current).toBe(2);
});

test("a game that was running from the start counts when it stops", () => {
  const { result, become } = watch(true);

  become(false);

  expect(result.current).toBe(1);
});

test("a render that changes nothing counts nothing", () => {
  const { result, become } = watch(true);
  become(false);

  become(false);

  expect(result.current).toBe(1);
});
