import { describe, expect, test } from "vitest";
import { isCutOff } from "./cut-off";

function text(scrollWidth: number, clientWidth: number): HTMLElement {
  const element = document.createElement("span");
  Object.defineProperty(element, "scrollWidth", { value: scrollWidth });
  Object.defineProperty(element, "clientWidth", { value: clientWidth });
  return element;
}

describe("isCutOff", () => {
  test("is true when the text is wider than the room it has", () => {
    expect(isCutOff(text(240, 120))).toBe(true);
    expect(isCutOff(text(121, 120))).toBe(true);
  });

  test("is false when the text fits", () => {
    expect(isCutOff(text(120, 120))).toBe(false);
    expect(isCutOff(text(80, 120))).toBe(false);
  });

  test("is false while there is no element to measure", () => {
    expect(isCutOff(null)).toBe(false);
  });
});
