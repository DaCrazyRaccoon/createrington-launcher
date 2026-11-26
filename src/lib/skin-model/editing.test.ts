import { describe, expect, it, vi } from "vitest";
import { createEditing, type Brush } from "./editing";
import { colourAt, hexOf, regionsOf } from "./paint";

const RED = hexOf(255, 0, 0);
const BLUE = hexOf(0, 0, 255);

function brush(tool: Brush["tool"], colour = RED, mirror = false): Brush {
  return { tool, colour, mirror, regions: regionsOf("classic") };
}

function blank() {
  return createEditing(new Uint8ClampedArray(64 * 64 * 4));
}

describe("editing a skin", () => {
  it("paints a stroke without gaps and tells its listeners", () => {
    const editing = blank();
    const told = vi.fn();
    editing.onChange(told);

    editing.stroke(brush("pencil"), null, [8, 8]);
    editing.stroke(brush("pencil"), [8, 8], [11, 8]);

    expect(colourAt(editing.pixels, 9, 8)).toBe(RED);
    expect(colourAt(editing.pixels, 11, 8)).toBe(RED);
    expect(told).toHaveBeenCalledTimes(2);
    expect(editing.revisionNow()).toBe(2);
  });

  it("takes a whole stroke back at once and brings it back again", () => {
    const editing = blank();
    editing.stroke(brush("pencil"), null, [8, 8]);
    editing.stroke(brush("pencil"), [8, 8], [11, 8]);
    editing.endStroke();
    editing.stroke(brush("fill", BLUE), null, [20, 20]);
    editing.endStroke();

    expect(editing.canUndo()).toBe(true);
    editing.undo();
    expect(colourAt(editing.pixels, 20, 20)).toBeNull();
    expect(colourAt(editing.pixels, 11, 8)).toBe(RED);
    editing.undo();
    expect(colourAt(editing.pixels, 8, 8)).toBeNull();
    expect(editing.canUndo()).toBe(false);

    editing.redo();
    editing.redo();
    expect(colourAt(editing.pixels, 20, 20)).toBe(BLUE);
    expect(editing.canRedo()).toBe(false);
  });

  it("forgets what was undone once the player paints again", () => {
    const editing = blank();
    editing.stroke(brush("pencil"), null, [8, 8]);
    editing.endStroke();
    editing.undo();

    editing.stroke(brush("pencil", BLUE), null, [9, 9]);
    editing.endStroke();

    expect(editing.canRedo()).toBe(false);
    expect(colourAt(editing.pixels, 8, 8)).toBeNull();
  });

  it("is unsaved from the first change until it is saved or undone", () => {
    const editing = blank();
    expect(editing.isDirty()).toBe(false);

    editing.stroke(brush("pencil"), null, [8, 8]);
    editing.endStroke();
    expect(editing.isDirty()).toBe(true);
    editing.undo();
    expect(editing.isDirty()).toBe(false);
    editing.redo();
    editing.markSaved();
    expect(editing.isDirty()).toBe(false);
  });

  it("picks the colour under the pointer and changes nothing", () => {
    const editing = blank();
    editing.stroke(brush("pencil", BLUE), null, [8, 8]);
    editing.endStroke();

    expect(editing.stroke(brush("pick"), null, [8, 8])).toBe(BLUE);
    expect(editing.stroke(brush("pick"), null, [9, 9])).toBeNull();
    expect(editing.revisionNow()).toBe(2);
  });

  it("records nothing for a stroke that changed no pixel", () => {
    const editing = blank();
    editing.stroke(brush("eraser"), null, [8, 8]);
    editing.stroke(brush("pencil"), null, [0, 0]);
    editing.endStroke();

    expect(editing.canUndo()).toBe(false);
    expect(editing.revisionNow()).toBe(0);
  });

  it("replaces a colour everywhere as one step", () => {
    const editing = blank();
    editing.stroke(brush("pencil"), null, [8, 8]);
    editing.stroke(brush("pencil"), null, [20, 20]);
    editing.endStroke();

    editing.stroke(brush("replace", BLUE), null, [8, 8]);
    editing.endStroke();

    expect(colourAt(editing.pixels, 20, 20)).toBe(BLUE);
    editing.undo();
    expect(colourAt(editing.pixels, 8, 8)).toBe(RED);
    expect(colourAt(editing.pixels, 20, 20)).toBe(RED);
  });

  it("shades a pixel once in a stroke and again in the next one", () => {
    const editing = blank();
    editing.stroke(brush("pencil", hexOf(100, 100, 100)), null, [8, 8]);
    editing.endStroke();

    editing.stroke(brush("lighten"), null, [8, 8]);
    editing.stroke(brush("lighten"), [8, 8], [8, 8]);
    const once = colourAt(editing.pixels, 8, 8);
    editing.endStroke();
    editing.stroke(brush("lighten"), null, [8, 8]);
    editing.endStroke();
    editing.stroke(brush("darken"), null, [8, 8]);
    editing.endStroke();

    expect(once).toBe(hexOf(113, 113, 113));
    expect(colourAt(editing.pixels, 8, 8)).toBe(once);
  });

  it("paints only what is shown", () => {
    const editing = blank();
    const headOnly = { shown: new Set([0]), layer: "both" as const };

    editing.stroke({ ...brush("pencil"), focus: headOnly }, null, [20, 20]);
    editing.stroke({ ...brush("pencil"), focus: headOnly }, null, [8, 8]);
    editing.endStroke();

    expect(colourAt(editing.pixels, 20, 20)).toBeNull();
    expect(colourAt(editing.pixels, 8, 8)).toBe(RED);
  });

  it("takes a whole picture as one step", () => {
    const editing = blank();
    const next = new Uint8ClampedArray(64 * 64 * 4);
    next.set([255, 0, 0, 255], (8 * 64 + 8) * 4);
    const told = vi.fn();
    editing.onChange(told);

    editing.take(next);

    expect(colourAt(editing.pixels, 8, 8)).toBe(RED);
    expect(editing.isDirty()).toBe(true);
    expect(told).toHaveBeenCalled();
    editing.undo();
    expect(colourAt(editing.pixels, 8, 8)).toBeNull();
    expect(editing.canUndo()).toBe(false);
  });

  it("keeps the last hundred steps", () => {
    const editing = blank();
    for (let step = 0; step < 130; step++) {
      editing.stroke(
        brush("pencil", Math.floor(step / 8) % 2 ? RED : BLUE),
        null,
        [8 + (step % 8), 8],
      );
      editing.endStroke();
    }
    let undone = 0;
    while (editing.canUndo()) {
      editing.undo();
      undone += 1;
    }

    expect(undone).toBe(99);
  });
});
