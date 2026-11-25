import { describe, expect, it } from "vitest";
import { editorActionOf, TOOLS, type EditorPress } from "./editorKeys";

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

  it("leaves other keys and other chords alone", () => {
    expect(editorActionOf(press("b", { ctrlKey: true }))).toBeNull();
    expect(editorActionOf(press("b", { altKey: true }))).toBeNull();
    expect(editorActionOf(press("q"))).toBeNull();
    expect(editorActionOf(press("Tab"))).toBeNull();
  });
});
