import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import { useScrollEdges, type ScrollEdges } from "./use-scroll-edges";

(
  globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }
).IS_REACT_ACT_ENVIRONMENT = true;

const VIEW_PX = 100;
const CONTENT_PX = 300;

let observers = 0;
let disconnects = 0;

class FakeResizeObserver {
  constructor() {
    observers += 1;
  }
  observe() {}
  disconnect() {
    disconnects += 1;
  }
}

function Probe({ count }: { count: number }) {
  const [ref, edges] = useScrollEdges<HTMLDivElement>();
  return createElement(
    "div",
    {
      ref,
      "data-above": String(edges.above),
      "data-below": String(edges.below),
    },
    createElement("div", null, String(count)),
  );
}

describe("useScrollEdges", () => {
  let host: HTMLDivElement;
  let root: Root;

  function area(): HTMLElement {
    const element = host.firstElementChild;
    if (!(element instanceof HTMLElement)) throw new Error("nothing rendered");
    return element;
  }

  function edges(): ScrollEdges {
    return {
      above: area().dataset.above === "true",
      below: area().dataset.below === "true",
    };
  }

  function scrollTo(top: number) {
    act(() => {
      area().scrollTop = top;
      area().dispatchEvent(new Event("scroll"));
    });
  }

  beforeEach(() => {
    observers = 0;
    disconnects = 0;
    vi.stubGlobal("ResizeObserver", FakeResizeObserver);
    host = document.createElement("div");
    root = createRoot(host);
    act(() => root.render(createElement(Probe, { count: 0 })));
    Object.defineProperty(area(), "clientHeight", { value: VIEW_PX });
    Object.defineProperty(area(), "scrollHeight", { value: CONTENT_PX });
  });

  afterEach(() => {
    act(() => root.unmount());
    vi.unstubAllGlobals();
  });

  test("shows only the edge that has something scrolled past it", () => {
    scrollTo(0);
    expect(edges()).toEqual({ above: false, below: true });
    scrollTo(100);
    expect(edges()).toEqual({ above: true, below: true });
    scrollTo(CONTENT_PX - VIEW_PX);
    expect(edges()).toEqual({ above: true, below: false });
  });

  test("keeps one observer across renders", () => {
    act(() => root.render(createElement(Probe, { count: 1 })));
    act(() => root.render(createElement(Probe, { count: 2 })));
    expect(observers).toBe(1);
    expect(disconnects).toBe(0);
  });

  test("stops observing when the area goes", () => {
    act(() => root.render(null));
    expect(disconnects).toBe(1);
  });
});
