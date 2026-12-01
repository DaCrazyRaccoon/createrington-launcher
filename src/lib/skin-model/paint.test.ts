import { i18n } from "@lingui/core";
import { describe, expect, it } from "vitest";
import {
  blankSheet,
  byTone,
  colourAt,
  coloursOf,
  ERASER_HINT,
  fillAt,
  hexOf,
  hoverLine,
  isOpen,
  isWhole,
  lineBetween,
  marksAt,
  matchesOf,
  mirroredAt,
  paintAt,
  paintsAlongADrag,
  previewOf,
  regionAt,
  regionLabel,
  regionsOf,
  replaceAt,
  rgbOf,
  selectLabel,
  SHADE_STEP,
  shadeAt,
  shadeOf,
  showOnlyLabel,
  shownColours,
  takenLabel,
  turnLabel,
  typedColour,
  usedLast,
  WHOLE_SKIN,
  withPartsOf,
  type Focus,
  type Region,
} from "./paint";
import { EVERY_PART } from "./parts";

const RED = hexOf(255, 0, 0);
const BLUE = hexOf(0, 0, 255);

function empty(): Uint8ClampedArray {
  return new Uint8ClampedArray(64 * 64 * 4);
}

describe("the regions of a skin", () => {
  it("are six faces for each of the six parts, on both layers", () => {
    expect(regionsOf("classic")).toHaveLength(6 * 6 * 2);
  });

  it("name the face a pixel belongs to, and none between the faces", () => {
    const regions = regionsOf("classic");
    const face = regionAt(regions, 8, 8);
    const hat = regionAt(regions, 40, 8);

    expect(face && regionLabel(face)).toBe("Head, front");
    expect(hat && regionLabel(hat)).toBe("Head, front, outer layer");
    expect(regionAt(regions, 0, 0)).toBeNull();
    expect(regionAt(regions, 63, 0)).toBeNull();
  });

  it("give a slim arm three columns on its front", () => {
    const slim = regionAt(regionsOf("slim"), 44, 20);
    expect(slim?.area).toEqual([44, 20, 3, 12]);
    expect(regionAt(regionsOf("slim"), 54, 20)).toBeNull();
    expect(regionAt(regionsOf("classic"), 54, 20)?.face).toBe("back");
  });
});

describe("the mirrored pixel", () => {
  const regions = regionsOf("classic");

  it("is across the middle on the head and the body", () => {
    expect(mirroredAt(regions, 8, 8)).toEqual([15, 8]);
    expect(mirroredAt(regions, 20, 20)).toEqual([27, 20]);
    expect(mirroredAt(regions, 0, 8)).toEqual([23, 8]);
  });

  it("is on the other arm or leg, the outer side staying outside", () => {
    expect(mirroredAt(regions, 44, 20)).toEqual([39, 52]);
    expect(mirroredAt(regions, 40, 20)).toEqual([43, 52]);
    expect(mirroredAt(regions, 4, 20)).toEqual([23, 52]);
    expect(mirroredAt(regions, 39, 52)).toEqual([44, 20]);
    expect(mirroredAt(regions, 44, 36)).toEqual([55, 52]);
  });

  it("is nowhere for a pixel no face uses", () => {
    expect(mirroredAt(regions, 0, 0)).toBeNull();
  });
});

describe("painting", () => {
  const regions = regionsOf("classic");

  it("colours a pixel, and its twin when mirrored", () => {
    const pixels = empty();

    expect(paintAt(pixels, regions, [8, 8], RED, false)).toBe(true);
    expect(paintAt(pixels, regions, [8, 8], RED, false)).toBe(false);
    expect(colourAt(pixels, 8, 8)).toBe(RED);
    expect(colourAt(pixels, 15, 8)).toBeNull();

    paintAt(pixels, regions, [9, 9], BLUE, true);
    expect(colourAt(pixels, 9, 9)).toBe(BLUE);
    expect(colourAt(pixels, 14, 9)).toBe(BLUE);
  });

  it("leaves pixels no face uses alone", () => {
    const pixels = empty();
    expect(paintAt(pixels, regions, [0, 0], RED, false)).toBe(false);
    expect(colourAt(pixels, 0, 0)).toBeNull();
  });

  it("erases on the outer layer only", () => {
    const pixels = empty();
    paintAt(pixels, regions, [8, 8], RED, false);
    paintAt(pixels, regions, [40, 8], RED, false);

    expect(paintAt(pixels, regions, [8, 8], null, false)).toBe(false);
    expect(paintAt(pixels, regions, [40, 8], null, false)).toBe(true);
    expect(colourAt(pixels, 8, 8)).toBe(RED);
    expect(colourAt(pixels, 40, 8)).toBeNull();
  });
});

describe("filling", () => {
  const regions = regionsOf("classic");

  it("colours the touching pixels of one colour and stops at the face", () => {
    const pixels = empty();
    paintAt(pixels, regions, [10, 8], BLUE, false);

    expect(fillAt(pixels, regions, [8, 8], RED, false)).toBe(true);

    expect(colourAt(pixels, 8, 8)).toBe(RED);
    expect(colourAt(pixels, 15, 15)).toBe(RED);
    expect(colourAt(pixels, 10, 8)).toBe(BLUE);
    expect(colourAt(pixels, 16, 8)).toBeNull();
    expect(colourAt(pixels, 8, 7)).toBeNull();
    expect(fillAt(pixels, regions, [8, 8], RED, false)).toBe(false);
  });

  it("fills the twin face too when mirrored", () => {
    const pixels = empty();
    fillAt(pixels, regions, [44, 20], RED, true);

    expect(colourAt(pixels, 47, 31)).toBe(RED);
    expect(colourAt(pixels, 36, 52)).toBe(RED);
    expect(colourAt(pixels, 39, 63)).toBe(RED);
  });
});

describe("lineBetween", () => {
  it("leaves no gap between two pixels of a fast stroke", () => {
    expect(lineBetween([0, 0], [3, 1])).toEqual([
      [0, 0],
      [1, 0],
      [2, 1],
      [3, 1],
    ]);
    expect(lineBetween([2, 2], [2, 2])).toEqual([[2, 2]]);
    expect(lineBetween([3, 0], [0, 0])).toHaveLength(4);
  });
});

describe("colours", () => {
  it("go to and from their hex form", () => {
    expect(hexOf(58, 123, 213)).toMatch(/^#3a7bd5$/);
    expect(rgbOf(hexOf(58, 123, 213))).toEqual([58, 123, 213]);
  });

  it("of a skin are listed by how much of it they cover", () => {
    const pixels = empty();
    const regions = regionsOf("classic");
    fillAt(pixels, regions, [8, 8], RED, false);
    paintAt(pixels, regions, [20, 20], BLUE, false);

    expect(coloursOf(pixels, 8)).toEqual([RED, BLUE]);
    expect(coloursOf(pixels, 1)).toEqual([RED]);
  });
});

describe("a new skin", () => {
  it("starts with every body face painted and an empty outer layer", () => {
    const pixels = blankSheet("classic");

    expect(colourAt(pixels, 8, 8)).toBe(hexOf(200, 200, 200));
    expect(colourAt(pixels, 20, 20)).toBe(hexOf(169, 169, 169));
    expect(colourAt(pixels, 40, 8)).toBeNull();
    expect(colourAt(pixels, 0, 0)).toBeNull();
  });
});

describe("what is shown", () => {
  const regions = regionsOf("classic");
  const headOnly: Focus = { shown: new Set([0]), layer: "both" };
  const outerOnly: Focus = { shown: EVERY_PART, layer: "outer" };

  it("is every part on both layers to begin with", () => {
    expect(isWhole(WHOLE_SKIN)).toBe(true);
    expect(isWhole(headOnly)).toBe(false);
    expect(isWhole(outerOnly)).toBe(false);
    expect(regions.every((region) => isOpen(region, WHOLE_SKIN))).toBe(true);
  });

  it("leaves a hidden part and a hidden layer unpainted", () => {
    const pixels = empty();

    expect(paintAt(pixels, regions, [20, 20], RED, false, headOnly)).toBe(
      false,
    );
    expect(paintAt(pixels, regions, [8, 8], RED, false, outerOnly)).toBe(false);
    expect(paintAt(pixels, regions, [8, 8], RED, false, headOnly)).toBe(true);
    expect(paintAt(pixels, regions, [40, 8], RED, false, outerOnly)).toBe(true);
    expect(colourAt(pixels, 20, 20)).toBeNull();
  });

  it("paints the twin only when the twin is shown", () => {
    const pixels = empty();
    const rightArm: Focus = { shown: new Set([2]), layer: "both" };

    paintAt(pixels, regions, [44, 20], RED, true, rightArm);

    expect(colourAt(pixels, 44, 20)).toBe(RED);
    expect(mirroredAt(regions, 44, 20)).toEqual([39, 52]);
    expect(colourAt(pixels, 39, 52)).toBeNull();
  });

  it("marks the pixel under the pointer and its twin", () => {
    expect(marksAt(regions, [8, 8], false, WHOLE_SKIN)).toEqual([[8, 8]]);
    expect(marksAt(regions, [8, 8], true, WHOLE_SKIN)).toEqual([
      [8, 8],
      [15, 8],
    ]);
    expect(marksAt(regions, [20, 20], true, headOnly)).toEqual([]);
    expect(marksAt(regions, [0, 0], true, WHOLE_SKIN)).toEqual([]);
  });
});

describe("replacing a colour", () => {
  const regions = regionsOf("classic");

  function painted(): Uint8ClampedArray {
    const pixels = empty();
    paintAt(pixels, regions, [8, 8], RED, false);
    paintAt(pixels, regions, [9, 9], RED, false);
    paintAt(pixels, regions, [20, 20], RED, false);
    paintAt(pixels, regions, [40, 8], RED, false);
    paintAt(pixels, regions, [10, 10], BLUE, false);
    return pixels;
  }

  it("changes every pixel of that colour and no other", () => {
    const pixels = painted();

    expect(matchesOf(pixels, regions, [8, 8])).toHaveLength(4);
    expect(replaceAt(pixels, regions, [8, 8], BLUE)).toBe(true);

    expect(coloursOf(pixels, 4)).toEqual([BLUE]);
    expect(replaceAt(pixels, regions, [8, 8], BLUE)).toBe(false);
  });

  it("stays inside what is shown", () => {
    const pixels = painted();
    const headBase: Focus = { shown: new Set([0]), layer: "base" };

    expect(matchesOf(pixels, regions, [8, 8], headBase)).toEqual([
      [8, 8],
      [9, 9],
    ]);
    replaceAt(pixels, regions, [8, 8], BLUE, headBase);

    expect(colourAt(pixels, 20, 20)).toBe(RED);
    expect(colourAt(pixels, 40, 8)).toBe(RED);
  });

  it("finds nothing on an empty pixel or on a hidden one", () => {
    const pixels = painted();
    const bodyOnly: Focus = { shown: new Set([1]), layer: "both" };

    expect(matchesOf(pixels, regions, [12, 12])).toEqual([]);
    expect(matchesOf(pixels, regions, [8, 8], bodyOnly)).toEqual([]);
  });

  it("shows before the click what Replace and Fill would change", () => {
    const pixels = painted();

    expect(previewOf(pixels, regions, "replace", [8, 8], false)).toHaveLength(
      4,
    );
    expect(previewOf(pixels, regions, "fill", [8, 8], false)).toEqual([[8, 8]]);
    expect(previewOf(pixels, regions, "fill", [12, 12], false)).toHaveLength(
      61,
    );
    expect(previewOf(pixels, regions, "fill", [12, 12], true)).toHaveLength(61);
    expect(previewOf(pixels, regions, "fill", [45, 21], true)).toHaveLength(96);
    expect(previewOf(pixels, regions, "pencil", [8, 8], false)).toEqual([]);
  });
});

describe("shading", () => {
  const regions = regionsOf("classic");
  const ORANGE = hexOf(240, 120, 30);

  it("makes a colour one step lighter or darker and keeps its hue", () => {
    const lighter = shadeOf(rgbOf(ORANGE), SHADE_STEP);
    const darker = shadeOf(rgbOf(ORANGE), -SHADE_STEP);

    expect(lighter).toEqual([242, 134, 54]);
    expect(darker).toEqual([229, 107, 15]);
    shadeOf(lighter, -SHADE_STEP).forEach((value, channel) =>
      expect(Math.abs(value - rgbOf(ORANGE)[channel])).toBeLessThan(2),
    );
  });

  it("keeps a grey grey and stops before white and black", () => {
    expect(shadeOf([128, 128, 128], SHADE_STEP)).toEqual([141, 141, 141]);
    expect(shadeOf([255, 255, 255], SHADE_STEP)).toEqual([247, 247, 247]);
    expect(shadeOf([0, 0, 0], -SHADE_STEP)).toEqual([8, 8, 8]);
  });

  it("shades a pixel once in a stroke, and its twin when mirrored", () => {
    const pixels = empty();
    const shaded = new Set<number>();
    paintAt(pixels, regions, [8, 8], ORANGE, true);

    expect(shadeAt(pixels, regions, [8, 8], SHADE_STEP, true, shaded)).toBe(
      true,
    );
    expect(shadeAt(pixels, regions, [8, 8], SHADE_STEP, true, shaded)).toBe(
      false,
    );

    expect(colourAt(pixels, 8, 8)).toBe(hexOf(242, 134, 54));
    expect(colourAt(pixels, 15, 8)).toBe(hexOf(242, 134, 54));
  });

  it("leaves an empty pixel empty", () => {
    const pixels = empty();

    expect(
      shadeAt(pixels, regions, [40, 8], SHADE_STEP, false, new Set()),
    ).toBe(false);
    expect(colourAt(pixels, 40, 8)).toBeNull();
  });
});

describe("the colours beside the picker", () => {
  it("keep their place: greys first, then by hue, the darker first", () => {
    const grey = hexOf(90, 90, 90);
    const black = hexOf(0, 0, 0);
    const darkRed = hexOf(120, 0, 0);
    const green = hexOf(0, 200, 0);

    expect(byTone([BLUE, RED, green, grey, darkRed, black])).toEqual([
      black,
      grey,
      darkRed,
      RED,
      green,
      BLUE,
    ]);
  });

  it("show as many as two rows hold, the least used ones left out", () => {
    const byUse = Array.from({ length: 30 }, (_, index) =>
      hexOf(index * 8, 0, 255 - index * 8),
    );

    expect(shownColours(byUse, 332)).toHaveLength(24);
    expect(shownColours(byUse, 332)).toEqual(byTone(byUse.slice(0, 24)));
    expect(shownColours(byUse, 332)).not.toContain(byUse[24]);
    expect(shownColours(byUse, 52)).toHaveLength(4);
    expect(shownColours(byUse, 2000)).toHaveLength(30);
    expect(shownColours(byUse, 0)).toEqual([]);
  });

  it("list what was used last first, once each", () => {
    expect(usedLast([RED, BLUE], BLUE, 8)).toEqual([BLUE, RED]);
    const green = hexOf(0, 255, 0);
    expect(usedLast([RED, BLUE], green, 2)).toEqual([green, RED]);
  });

  it("are read from what is typed or pasted", () => {
    const typed = hexOf(58, 123, 213);
    expect(typedColour(typed.toUpperCase())).toBe(typed);
    expect(typedColour(typed.slice(1))).toBe(typed);
    expect(typedColour(" 0f8 ")).toBe(hexOf(0, 255, 136));
    expect(typedColour("#12345")).toBeNull();
    expect(typedColour("orange")).toBeNull();
  });
});

describe("taking parts of another skin", () => {
  const classic = regionsOf("classic");
  const slim = regionsOf("slim");

  function filled(regions: Region[], colour: string): Uint8ClampedArray {
    const pixels = empty();
    for (const { area } of regions) {
      const [left, top, width, height] = area;
      for (let y = top; y < top + height; y++) {
        for (let x = left; x < left + width; x++) {
          paintAt(pixels, regions, [x, y], colour, false);
        }
      }
    }
    return pixels;
  }

  it("puts the picked part on the skin and leaves the rest", () => {
    const own = filled(classic, RED);
    const mixed = withPartsOf(own, classic, filled(classic, BLUE), classic, {
      shown: new Set([0]),
      layer: "both",
    });

    expect(colourAt(mixed, 8, 8)).toBe(BLUE);
    expect(colourAt(mixed, 40, 8)).toBe(BLUE);
    expect(colourAt(mixed, 20, 20)).toBe(RED);
    expect(colourAt(own, 8, 8)).toBe(RED);
  });

  it("takes one layer when asked, empty pixels included", () => {
    const theirs = empty();
    paintAt(theirs, classic, [40, 8], BLUE, false);
    const mixed = withPartsOf(filled(classic, RED), classic, theirs, classic, {
      shown: new Set([0]),
      layer: "outer",
    });

    expect(colourAt(mixed, 40, 8)).toBe(BLUE);
    expect(colourAt(mixed, 41, 8)).toBeNull();
    expect(colourAt(mixed, 8, 8)).toBe(RED);
  });

  it("fits an arm of four columns into three and back", () => {
    const wide = empty();
    for (let column = 0; column < 4; column++) {
      paintAt(wide, classic, [44 + column, 20], hexOf(column, 0, 0), false);
    }
    const arm: Focus = { shown: new Set([2]), layer: "base" };
    const narrow = withPartsOf(empty(), slim, wide, classic, arm);

    expect([44, 45, 46].map((x) => colourAt(narrow, x, 20))).toEqual([
      hexOf(0, 0, 0),
      hexOf(2, 0, 0),
      hexOf(3, 0, 0),
    ]);
    const back = withPartsOf(empty(), classic, narrow, slim, arm);
    expect([44, 45, 46, 47].map((x) => colourAt(back, x, 20))).toEqual([
      hexOf(0, 0, 0),
      hexOf(2, 0, 0),
      hexOf(2, 0, 0),
      hexOf(3, 0, 0),
    ]);
  });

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

  it("knows which tools paint along a drag", () => {
    expect(
      (["pencil", "eraser", "lighten", "darken"] as const).every(
        paintsAlongADrag,
      ),
    ).toBe(true);
    expect((["fill", "pick", "replace"] as const).some(paintsAlongADrag)).toBe(
      false,
    );
  });
});
