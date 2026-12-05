import { describe, expect, test } from "vitest";
import { tileColumns, trackWidths } from "./track-widths";

describe("trackWidths", () => {
  test("keeps a fixed track at its width", () => {
    const { widths } = trackWidths([
      { width: 52, grow: 0 },
      { width: 240, grow: 1 },
    ]);
    expect(widths[0]).toBe("52px");
  });

  test("counts the reserved width into the minimum width", () => {
    const { minWidth } = trackWidths(
      [{ width: 56, grow: 0 }, { width: 240 }],
      90,
    );
    expect(minWidth).toBe(386);
  });

  test("splits the extra width by grow", () => {
    const { widths } = trackWidths([
      { width: 240, grow: 3 },
      { width: 180, grow: 2 },
      { width: 120, grow: 1 },
    ]);
    expect(widths).toEqual([
      `calc(240px + max(0px, 100cqw - 540px) * ${3 / 6})`,
      `calc(180px + max(0px, 100cqw - 540px) * ${2 / 6})`,
      `calc(120px + max(0px, 100cqw - 540px) * ${1 / 6})`,
    ]);
  });

  test("grows a track that names no grow", () => {
    const { widths } = trackWidths([{ width: 124 }, { width: 176 }]);
    expect(widths).toEqual([
      `calc(124px + max(0px, 100cqw - 300px) * ${1 / 2})`,
      `calc(176px + max(0px, 100cqw - 300px) * ${1 / 2})`,
    ]);
  });

  test("gives fixed widths when no track grows", () => {
    const { widths } = trackWidths([
      { width: 124, grow: 0 },
      { width: 176, grow: 0 },
    ]);
    expect(widths).toEqual(["124px", "176px"]);
  });
});

describe("tileColumns", () => {
  test("never makes a tile wider than its container", () => {
    expect(tileColumns(260).gridTemplateColumns).toBe(
      "repeat(auto-fill, minmax(min(260px, 100%), 1fr))",
    );
  });
});
