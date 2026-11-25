import { act } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { useCopied } from "@/hooks/use-copied";
import { renderHookWith } from "@/test/render";

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
});

test("nothing is copied until something flashes", () => {
  const { result } = renderHookWith(() => useCopied());

  expect(result.current.copied).toBeNull();
});

test("a flash names what was copied and is gone after two seconds", () => {
  const { result } = renderHookWith(() => useCopied());

  act(() => result.current.flash("world"));
  expect(result.current.copied).toBe("world");

  act(() => vi.advanceTimersByTime(1999));
  expect(result.current.copied).toBe("world");

  act(() => vi.advanceTimersByTime(1));
  expect(result.current.copied).toBeNull();
});

test("a second flash starts the two seconds again", () => {
  const { result } = renderHookWith(() => useCopied());

  act(() => result.current.flash("first"));
  act(() => vi.advanceTimersByTime(1500));
  act(() => result.current.flash("second"));
  act(() => vi.advanceTimersByTime(1500));

  expect(result.current.copied).toBe("second");
});

test("a flash without a name still counts as copied", () => {
  const { result } = renderHookWith(() => useCopied());

  act(() => result.current.flash());

  expect(result.current.copied).not.toBeNull();
});
