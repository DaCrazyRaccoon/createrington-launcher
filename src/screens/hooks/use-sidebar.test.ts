import { act } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, test } from "vitest";
import { renderHookWith } from "@/test/render";
import { useSidebar } from "./use-sidebar";

const STORED_AS = "sidebar-collapsed";
const DESKTOP_PX = window.innerWidth;

function widen(px: number) {
  Object.defineProperty(window, "innerWidth", {
    value: px,
    configurable: true,
  });
}

describe("useSidebar", () => {
  beforeEach(() => {
    localStorage.clear();
  });

  afterEach(() => {
    widen(DESKTOP_PX);
    localStorage.clear();
  });

  test("starts open in a wide window and collapsed in a narrow one", () => {
    widen(1000);
    expect(renderHookWith(() => useSidebar()).result.current.collapsed).toBe(
      false,
    );

    widen(999);
    expect(renderHookWith(() => useSidebar()).result.current.collapsed).toBe(
      true,
    );
  });

  test("starts as the player left it, whatever the width", () => {
    widen(1400);
    localStorage.setItem(STORED_AS, "true");
    expect(renderHookWith(() => useSidebar()).result.current.collapsed).toBe(
      true,
    );

    widen(800);
    localStorage.setItem(STORED_AS, "false");
    expect(renderHookWith(() => useSidebar()).result.current.collapsed).toBe(
      false,
    );
  });

  test("a toggle flips the sidebar and is kept for the next start", () => {
    widen(1400);
    const { result, unmount } = renderHookWith(() => useSidebar());

    act(() => result.current.toggle());
    expect(result.current.collapsed).toBe(true);
    expect(localStorage.getItem(STORED_AS)).toBe("true");

    act(() => result.current.toggle());
    expect(result.current.collapsed).toBe(false);
    expect(localStorage.getItem(STORED_AS)).toBe("false");

    act(() => result.current.toggle());
    unmount();
    expect(renderHookWith(() => useSidebar()).result.current.collapsed).toBe(
      true,
    );
  });
});
