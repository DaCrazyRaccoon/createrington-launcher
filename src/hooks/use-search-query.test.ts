import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import { useSearchQuery, type SearchQuery } from "./use-search-query";

(
  globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }
).IS_REACT_ACT_ENVIRONMENT = true;

interface Typist {
  type: (text: string) => void;
  wait: (ms: number) => void;
  submit: () => void;
  query: () => string;
  leave: () => void;
}

function sitDown(): Typist {
  let latest: SearchQuery | null = null;
  function Probe({ text }: { text: string }) {
    latest = useSearchQuery(text);
    return null;
  }
  const root: Root = createRoot(document.createElement("div"));
  const current = () => {
    if (!latest) throw new Error("nothing rendered");
    return latest;
  };
  return {
    type: (text) => act(() => root.render(createElement(Probe, { text }))),
    wait: (ms) => act(() => vi.advanceTimersByTime(ms)),
    submit: () => act(() => current().submit()),
    query: () => current().query,
    leave: () => act(() => root.unmount()),
  };
}

describe("useSearchQuery", () => {
  let typist: Typist;

  beforeEach(() => {
    vi.useFakeTimers();
    typist = sitDown();
  });

  afterEach(() => {
    typist.leave();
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
