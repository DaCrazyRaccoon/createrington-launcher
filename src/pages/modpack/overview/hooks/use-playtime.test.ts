import { act, waitFor } from "@testing-library/react";
import { expect, test } from "vitest";
import type { Playtime } from "@/lib/game";
import { deferred, fails, type Args } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { usePlaytime } from "./use-playtime";

const FIRST: Playtime = { lastPlayedAt: 1_600_000_000, playedSeconds: 60 };
const SECOND: Playtime = { lastPlayedAt: null, playedSeconds: 0 };

test("asks again when the game starts or stops", async () => {
  const shown = { playing: false };
  const { result, rerender, backend } = renderHookWith(
    () => usePlaytime("first", shown.playing),
    { game_playtime: FIRST },
  );
  await waitFor(() => expect(result.current).toEqual(FIRST));

  backend.answer("game_playtime", { ...FIRST, playedSeconds: 120 });
  shown.playing = true;
  rerender();

  await waitFor(() => expect(result.current?.playedSeconds).toBe(120));
  expect(backend.argsOf("game_playtime")).toHaveLength(2);
});

test("forgets the playtime of the instance it left at once", async () => {
  const other = deferred<Playtime>();
  const shown = { instance: "first" };
  const { result, rerender } = renderHookWith(
    () => usePlaytime(shown.instance, false),
    {
      game_playtime: ({ instance }: Args) =>
        instance === "first" ? FIRST : other.promise,
    },
  );
  await waitFor(() => expect(result.current).toEqual(FIRST));

  shown.instance = "second";
  rerender();
  expect(result.current).toBeNull();

  await act(async () => other.resolve(SECOND));
  expect(result.current).toEqual(SECOND);
});

test("drops an answer that arrives after a newer question", async () => {
  const slow = deferred<Playtime>();
  const shown = { instance: "first" };
  const { result, rerender } = renderHookWith(
    () => usePlaytime(shown.instance, false),
    {
      game_playtime: ({ instance }: Args) =>
        instance === "first" ? slow.promise : SECOND,
    },
  );

  shown.instance = "second";
  rerender();
  await waitFor(() => expect(result.current).toEqual(SECOND));

  await act(async () => slow.resolve(FIRST));
  expect(result.current).toEqual(SECOND);
});

test("keeps what it had when the playtime cannot be read", async () => {
  const shown = { playing: false };
  const { result, rerender, backend } = renderHookWith(
    () => usePlaytime("first", shown.playing),
    { game_playtime: FIRST },
  );
  await waitFor(() => expect(result.current).toEqual(FIRST));

  backend.answer("game_playtime", fails({ kind: "io", message: "Locked." }));
  shown.playing = true;
  rerender();
  await waitFor(() => expect(backend.argsOf("game_playtime")).toHaveLength(2));
  await act(async () => undefined);

  expect(result.current).toEqual(FIRST);
});
