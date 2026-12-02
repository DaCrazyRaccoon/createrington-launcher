import { i18n } from "@lingui/core";
import { describe, expect, it } from "vitest";
import { hexOf, paintAt, regionAt, regionsOf, type Focus } from "./paint";
import {
  ERASER_HINT,
  hoverLine,
  regionLabel,
  selectLabel,
  showOnlyLabel,
  takenLabel,
  turnLabel,
} from "./paint-labels";
import { EVERY_PART } from "./parts";

const RED = hexOf(255, 0, 0);

function empty(): Uint8ClampedArray {
  return new Uint8ClampedArray(64 * 64 * 4);
}

describe("the name of a region", () => {
  it("says the part, the face and the outer layer", () => {
    const regions = regionsOf("classic");
    const face = regionAt(regions, 8, 8);
    const hat = regionAt(regions, 40, 8);

    expect(face && regionLabel(face)).toBe("Head, front");
    expect(hat && regionLabel(hat)).toBe("Head, front, outer layer");
  });
});

describe("taking parts of another skin", () => {
  it("names what the button takes", () => {
    expect(takenLabel(new Set())).toBe("Copy parts");
    expect(takenLabel(new Set([0]))).toBe("Copy head");
    expect(takenLabel(new Set([2]))).toBe("Copy right arm");
    expect(takenLabel(new Set([0, 1, 2]))).toBe("Copy 3 parts");
    expect(takenLabel(EVERY_PART)).toBe("Copy all");
  });

  it("names a part in whole sentences", () => {
    expect(showOnlyLabel(0)).toBe("Show only the head");
    expect(showOnlyLabel(5)).toBe("Show only the left leg");
    expect(selectLabel(1, false)).toBe("Select the body");
    expect(selectLabel(3, true)).toBe("Deselect the left arm");
    expect(turnLabel(2)).toBe("Turn the right arm");
    expect(turnLabel(4)).toBe("Turn the right leg");
  });
});

describe("the line under the stage", () => {
  const regions = regionsOf("classic");
  const pixels = empty();
  paintAt(pixels, regions, [8, 8], RED, false);

  it("names the face under the pointer, and nothing between the faces", () => {
    expect(hoverLine(pixels, regions, "pencil", [8, 8], 0)).toBe("Head, front");
    expect(hoverLine(pixels, regions, "pencil", [0, 0], 0)).toBeNull();
  });

  it("says why nothing paints on what is hidden", () => {
    const headBase: Focus = { shown: new Set([0]), layer: "base" };

    expect(hoverLine(pixels, regions, "pencil", [20, 20], 0, headBase)).toBe(
      "Body is hidden. Show it to paint.",
    );
    expect(hoverLine(pixels, regions, "pencil", [40, 8], 0, headBase)).toBe(
      "The outer layer is hidden. Select it to paint.",
    );
    expect(
      hoverLine(pixels, regions, "pencil", [8, 8], 0, {
        shown: EVERY_PART,
        layer: "outer",
      }),
    ).toBe("The base layer is hidden. Select it to paint.");
  });

  it("says that the base layer cannot be erased", () => {
    expect(hoverLine(pixels, regions, "eraser", [8, 8], 0)).toBe(
      i18n._(ERASER_HINT),
    );
    expect(hoverLine(pixels, regions, "eraser", [40, 8], 0)).toBe(
      "Head, front, outer layer",
    );
  });

  it("counts what Replace would change", () => {
    const headOnly: Focus = { shown: new Set([0]), layer: "both" };

    expect(hoverLine(pixels, regions, "replace", [8, 8], 1)).toBe(
      `Replace ${RED} on 1 pixel`,
    );
    expect(hoverLine(pixels, regions, "replace", [8, 8], 12, headOnly)).toBe(
      `Replace ${RED} on 12 visible pixels`,
    );
    expect(hoverLine(pixels, regions, "replace", [9, 9], 0)).toBe(
      "Head, front",
    );
  });
});
