import type { MouseEvent } from "react";
import { describe, expect, test, vi } from "vitest";
import { menuPointOf } from "./menu-point";

function menuEvent(clientX: number, clientY: number) {
  const preventDefault = vi.fn();
  const event = {
    clientX,
    clientY,
    preventDefault,
    currentTarget: {
      getBoundingClientRect: () => ({ left: 40, bottom: 120 }),
    },
  } as unknown as MouseEvent<Element>;
  return { event, preventDefault };
}

describe("menuPointOf", () => {
  test("is where the pointer was", () => {
    expect(menuPointOf(menuEvent(310, 205).event)).toEqual({ x: 310, y: 205 });
  });

  test("is under the row's left edge when the keyboard asked for the menu", () => {
    expect(menuPointOf(menuEvent(0, 0).event)).toEqual({ x: 48, y: 120 });
  });

  test("leaves the event alone", () => {
    const { event, preventDefault } = menuEvent(310, 205);
    menuPointOf(event);
    expect(preventDefault).not.toHaveBeenCalled();
  });
});
