import { expect, test } from "vitest";
import { boxOf, keysIn, numberFormsOf, wordsFor } from "./numbers";

const labels = (language: string, exact?: string[]) =>
  numberFormsOf(language, exact).map(({ key, label }) => `${key}: ${label}`);

test("names the forms a language has for whole numbers by the numbers that use them", () => {
  expect(labels("sk")).toEqual(["one: 1", "few: 2, 3, 4", "other: 0, 5, 6 …"]);
  expect(labels("cs")).toEqual(["one: 1", "few: 2, 3, 4", "other: 0, 5, 6 …"]);
  expect(labels("de")).toEqual(["one: 1", "other: 0, 2, 3 …"]);
});

test("puts an exact number a text has words for first, and out of the form it would use", () => {
  expect(labels("sk", ["=0"])).toEqual([
    "=0: 0",
    "one: 1",
    "few: 2, 3, 4",
    "other: 5, 6, 7 …",
  ]);
});

test("gives each form a number to show a box's result with", () => {
  expect(numberFormsOf("sk").map(({ sample }) => sample)).toEqual([1, 3, 5]);
  expect(numberFormsOf("de").map(({ sample }) => sample)).toEqual([1, 2]);
});

test("orders the filled forms as a file has them", () => {
  expect(
    keysIn({ other: "c", few: "", one: "a", "=0": "none", many: "b" }),
  ).toEqual(["=0", "one", "many", "other"]);
});

test("finds the box of a number, and the words it takes", () => {
  expect(boxOf("sk", 3, [])).toBe("few");
  expect(boxOf("sk", 0, ["=0"])).toBe("=0");
  expect(boxOf("sk", 0, [])).toBe("other");

  const forms = { "=0": "nič", one: "# svet", other: "# svetov" };
  expect(wordsFor(forms, "sk", 0)).toBe("nič");
  expect(wordsFor(forms, "sk", 1)).toBe("# svet");
  expect(wordsFor(forms, "sk", 3)).toBe("# svetov");
  expect(wordsFor({ "=0": "", other: "# svetov" }, "sk", 0)).toBe("# svetov");
  expect(wordsFor({}, "sk", 3)).toBe("");
});
