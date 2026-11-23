import { describe, expect, test } from "vitest";
import { isRefusal, problemOf, refusal, type Refusal } from "./draft";

type Values = { width: string; height: string };

describe("refusal", () => {
  test("carries the sentence Rust gave and the field it belongs to", () => {
    expect(
      refusal<Values>("width", { kind: "window-size", message: "Too wide." }),
    ).toEqual({ field: "width", message: "Too wide." });
  });

  test("has a sentence of its own for a failure without one", () => {
    expect(refusal<Values>(null, new Error("x"))).toEqual({
      field: null,
      message: "The settings could not be saved.",
    });
  });
});

describe("isRefusal", () => {
  test("tells a refusal from a failure and from anything else", () => {
    expect(isRefusal({ field: null, message: "No." })).toBe(true);
    expect(isRefusal({ kind: "settings", message: "No." })).toBe(false);
    expect(isRefusal(null)).toBe(false);
    expect(isRefusal("No.")).toBe(false);
  });
});

describe("problemOf", () => {
  const refused: Refusal<Values> = { field: "width", message: "Too wide." };

  test("is the sentence on the row of the refused field", () => {
    expect(problemOf(refused, "width")).toBe("Too wide.");
  });

  test("is nothing on another row, for the whole form and while nothing is refused", () => {
    expect(problemOf(refused, "height")).toBeNull();
    expect(
      problemOf<Values>({ field: null, message: "No." }, "width"),
    ).toBeNull();
    expect(problemOf<Values>(null, "width")).toBeNull();
  });
});
