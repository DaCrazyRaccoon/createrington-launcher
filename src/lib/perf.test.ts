import { beforeEach, expect, test } from "vitest";
import { markMainRendered } from "./perf";

const MARK = "main-rendered";

beforeEach(() => {
  performance.clearMarks(MARK);
});

test("marks the moment the main screen was first drawn", () => {
  markMainRendered();

  expect(performance.getEntriesByName(MARK)).toHaveLength(1);
});

test("keeps the first mark when the main screen is drawn again", () => {
  markMainRendered();
  const [first] = performance.getEntriesByName(MARK);

  markMainRendered();

  expect(performance.getEntriesByName(MARK)).toEqual([first]);
});
