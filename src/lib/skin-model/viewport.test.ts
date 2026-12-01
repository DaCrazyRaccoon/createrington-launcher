import { describe, expect, it } from "vitest";
import {
  fittedTo,
  isFitted,
  MOST_SCALE,
  pannedBy,
  pixelAt,
  shareLabel,
  zoomedAt,
  zoomLabel,
} from "./viewport";

const ROOM = { width: 672, height: 352 };

describe("the view of the sheet", () => {
  it("prints a zoom as a whole percentage", () => {
    expect(shareLabel(1)).toBe("100%");
    expect(shareLabel(1.234)).toBe("123%");
  });

  it("starts with the whole sheet in the middle of the room", () => {
    const view = fittedTo(ROOM);

    expect(view.scale).toBe(5);
    expect(view.x).toBe((672 - 320) / 2);
    expect(view.y).toBe(16);
    expect(isFitted(view, ROOM)).toBe(true);
    expect(zoomLabel(view, ROOM)).toBe("100%");
  });

  it("zooms around the pixel under the pointer", () => {
    const fitted = fittedTo(ROOM);
    const at: [number, number] = [fitted.x + 10 * 5 + 2, fitted.y + 20 * 5 + 2];

    const zoomed = zoomedAt(fitted, ROOM, 4, at);

    expect(zoomed.scale).toBe(20);
    expect(pixelAt(zoomed, at)).toEqual([10, 20]);
    expect(isFitted(zoomed, ROOM)).toBe(false);
    expect(zoomLabel(zoomed, ROOM)).toBe("400%");
  });

  it("never zooms out past the whole sheet or in past the limit", () => {
    const fitted = fittedTo(ROOM);

    expect(zoomedAt(fitted, ROOM, 0.1, [100, 100])).toEqual(fitted);
    expect(zoomedAt(fitted, ROOM, 1000, [100, 100]).scale).toBe(MOST_SCALE);
  });

  it("pans only as far as the sheet reaches", () => {
    const zoomed = zoomedAt(fittedTo(ROOM), ROOM, 4, [336, 176]);

    const farLeft = pannedBy(zoomed, ROOM, 100_000, 0);
    const farRight = pannedBy(zoomed, ROOM, -100_000, 0);

    expect(farLeft.x).toBe(16);
    expect(farRight.x).toBe(672 - 64 * 20 - 16);
    expect(pannedBy(fittedTo(ROOM), ROOM, 50, 50)).toEqual(fittedTo(ROOM));
  });

  it("tells which pixel a point is over, and none outside the sheet", () => {
    const view = fittedTo(ROOM);

    expect(pixelAt(view, [view.x, view.y])).toEqual([0, 0]);
    expect(pixelAt(view, [view.x + 319, view.y + 319])).toEqual([63, 63]);
    expect(pixelAt(view, [view.x - 1, view.y])).toBeNull();
    expect(pixelAt(view, [view.x + 320, view.y])).toBeNull();
  });
});
