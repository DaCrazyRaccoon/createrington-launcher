import { describe, expect, it } from "vitest";
import { tileGridShape } from "@/lib/tileGrid";

const SIZES = { minTileWidth: 240, gap: 12, captionHeight: 22 };

describe("tileGridShape", () => {
  it("fits as many columns as the width holds with their gaps", () => {
    expect(tileGridShape(491, 10, SIZES).columns).toBe(1);
    expect(tileGridShape(492, 10, SIZES).columns).toBe(2);
    expect(tileGridShape(743, 10, SIZES).columns).toBe(2);
    expect(tileGridShape(744, 10, SIZES).columns).toBe(3);
  });

  it("keeps one column when the width is under one tile", () => {
    expect(tileGridShape(180, 3, SIZES)).toEqual({
      columns: 1,
      rows: 3,
      rowHeight: Math.round((180 * 9) / 16 + 22),
    });
  });

  it("counts a partly filled last row", () => {
    expect(tileGridShape(744, 2000, SIZES).rows).toBe(667);
    expect(tileGridShape(744, 3, SIZES).rows).toBe(1);
    expect(tileGridShape(744, 0, SIZES).rows).toBe(0);
  });

  it("gives a whole row height from the picture and the caption", () => {
    const { rowHeight } = tileGridShape(1000, 10, SIZES);
    expect(rowHeight).toBe(Math.round((((1000 - 36) / 4) * 9) / 16 + 22));
    expect(Number.isInteger(rowHeight)).toBe(true);
  });
});
