import { i18n } from "@lingui/core";
import { describe, expect, it } from "vitest";
import {
  BESIDE_HINT,
  editorActionOf,
  MODEL_HINT,
  PAN_HINT,
  restingLine,
  swapLabel,
  TOOLS,
  ZOOMED_HINT,
  type EditorPress,
} from "./editor-keys";

function press(key: string, held: Partial<EditorPress> = {}): EditorPress {
  return {
    key,
    ctrlKey: false,
    metaKey: false,
    altKey: false,
    shiftKey: false,
    ...held,
  };
}

describe("editorActionOf", () => {
  it("picks each tool by the key its tooltip shows", () => {
    for (const { tool, keys } of TOOLS) {
      expect(editorActionOf(press(keys))).toEqual({ act: "tool", tool });
      expect(editorActionOf(press(keys.toLowerCase()))).toEqual({
        act: "tool",
        tool,
      });
    }
  });

  it("undoes and redoes with the usual keys", () => {
    expect(editorActionOf(press("z", { ctrlKey: true }))).toEqual({
      act: "undo",
    });
    expect(
      editorActionOf(press("Z", { ctrlKey: true, shiftKey: true })),
    ).toEqual({ act: "redo" });
    expect(editorActionOf(press("y", { ctrlKey: true }))).toEqual({
      act: "redo",
    });
    expect(editorActionOf(press("z", { metaKey: true }))).toEqual({
      act: "undo",
    });
  });

  it("zooms, fits and switches the mirror and the grid", () => {
    expect(editorActionOf(press("+"))).toEqual({ act: "zoom-in" });
    expect(editorActionOf(press("="))).toEqual({ act: "zoom-in" });
    expect(editorActionOf(press("-"))).toEqual({ act: "zoom-out" });
    expect(editorActionOf(press("0"))).toEqual({ act: "fit" });
    expect(editorActionOf(press("m"))).toEqual({ act: "mirror" });
    expect(editorActionOf(press("h"))).toEqual({ act: "grid" });
  });

  it("swaps the views and takes the player apart", () => {
    expect(editorActionOf(press("v"))).toEqual({ act: "swap" });
    expect(editorActionOf(press("X"))).toEqual({ act: "apart" });
  });

  it("gives every tool a key of its own", () => {
    const keys = TOOLS.map((tool) => tool.keys);
    expect(new Set(keys).size).toBe(keys.length);
    expect(keys.some((key) => "MHVX".includes(key))).toBe(false);
  });

  it("leaves other keys and other chords alone", () => {
    expect(editorActionOf(press("b", { ctrlKey: true }))).toBeNull();
    expect(editorActionOf(press("b", { altKey: true }))).toBeNull();
    expect(editorActionOf(press("q"))).toBeNull();
    expect(editorActionOf(press("Tab"))).toBeNull();
  });
});

describe("the line under the stage when nothing is under the pointer", () => {
  it("speaks for the view the pointer is over, else for the large one", () => {
    expect(restingLine("sheet", "model", true)).toBe(i18n._(PAN_HINT));
    expect(restingLine(null, "sheet", true)).toBe(i18n._(PAN_HINT));
    expect(restingLine(null, "model", true)).toBe(i18n._(MODEL_HINT));
    expect(restingLine("model", "sheet", true)).toBe(i18n._(BESIDE_HINT));
  });

  it("says how to move a model that is zoomed in", () => {
    expect(restingLine("model", "sheet", false)).toBe(i18n._(ZOOMED_HINT));
    expect(restingLine(null, "model", false)).toBe(i18n._(ZOOMED_HINT));
    expect(restingLine("sheet", "sheet", false)).toBe(i18n._(PAN_HINT));
  });

  it("names what the swap makes large", () => {
    expect(swapLabel("sheet")).toBe("Enlarge model");
    expect(swapLabel("model")).toBe("Enlarge sheet");
  });
});
