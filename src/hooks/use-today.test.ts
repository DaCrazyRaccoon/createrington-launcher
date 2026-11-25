import { act } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { renderHookWith } from "@/test/render";
import { useToday } from "./use-today";

beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(new Date(2026, 10, 24, 23, 58, 30));
});

afterEach(() => {
  vi.useRealTimers();
});

test("is the start of the local day, and moves on within a minute of midnight", () => {
  const { result } = renderHookWith(() => useToday());
  expect(result.current).toBe(new Date(2026, 10, 24).getTime());

  act(() => vi.advanceTimersByTime(60_000));
  expect(result.current).toBe(new Date(2026, 10, 24).getTime());

  act(() => vi.advanceTimersByTime(60_000));
  expect(result.current).toBe(new Date(2026, 10, 25).getTime());
});

test("stops checking once nothing shows the day", () => {
  const { unmount } = renderHookWith(() => useToday());

  unmount();

  expect(vi.getTimerCount()).toBe(0);
});
