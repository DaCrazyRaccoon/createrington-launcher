import { act } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import { renderHookWith } from "@/test/render";
import { useSearchQuery } from "./use-search-query";

interface Typist {
  type: (text: string) => void;
  wait: (ms: number) => void;
  submit: () => void;
  query: () => string;
}

function sitDown(): Typist {
  const typed = { text: "" };
  const { result, rerender } = renderHookWith(() => useSearchQuery(typed.text));
  return {
    type: (text) => {
      typed.text = text;
      rerender();
    },
    wait: (ms) => act(() => vi.advanceTimersByTime(ms)),
    submit: () => act(() => result.current.submit()),
    query: () => result.current.query,
  };
}

describe("useSearchQuery", () => {
  let typist: Typist;

  beforeEach(() => {
    vi.useFakeTimers();
    typist = sitDown();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  test("searches 500 ms after the last keystroke", () => {
    typist.type("so");
    typist.wait(499);
    expect(typist.query()).toBe("");
    typist.wait(1);
    expect(typist.query()).toBe("so");
  });

  test("another keystroke starts the pause over", () => {
    typist.type("so");
    typist.wait(300);
    typist.type("sod");
    typist.wait(300);
    expect(typist.query()).toBe("");
    typist.wait(200);
    expect(typist.query()).toBe("sod");
  });

  test("one character lists instead of searching", () => {
    typist.type("s");
    typist.wait(500);
    expect(typist.query()).toBe("");
  });

  test("a submitted character stays searched when the pause ends", () => {
    typist.type("s");
    typist.submit();
    expect(typist.query()).toBe("s");
    typist.wait(500);
    expect(typist.query()).toBe("s");
  });
});
