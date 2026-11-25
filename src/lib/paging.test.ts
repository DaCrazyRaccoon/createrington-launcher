import { describe, expect, test } from "vitest";
import { loadingRowCount, pageItems } from "./paging";

describe("loadingRowCount", () => {
  test("holds a full page while the total is not known", () => {
    expect(loadingRowCount(0, 20, 0)).toBe(20);
  });

  test("holds a full page for a page in the middle", () => {
    expect(loadingRowCount(1, 20, 95)).toBe(20);
  });

  test("holds only the rows the last page has", () => {
    expect(loadingRowCount(4, 20, 95)).toBe(15);
    expect(loadingRowCount(0, 20, 3)).toBe(3);
  });

  test("holds one row for a page past the end", () => {
    expect(loadingRowCount(5, 20, 95)).toBe(1);
  });
});

describe("pageItems", () => {
  test("lists every page up to five", () => {
    expect(pageItems(0, 1)).toEqual([0]);
    expect(pageItems(2, 5)).toEqual([0, 1, 2, 3, 4]);
    expect(pageItems(0, 0)).toEqual([]);
  });

  test("shows the first four and the last near the start", () => {
    expect(pageItems(0, 10)).toEqual([0, 1, 2, 3, "gap", 9]);
    expect(pageItems(2, 10)).toEqual([0, 1, 2, 3, "gap", 9]);
  });

  test("shows the first and the last four near the end", () => {
    expect(pageItems(7, 10)).toEqual([0, "gap", 6, 7, 8, 9]);
    expect(pageItems(9, 10)).toEqual([0, "gap", 6, 7, 8, 9]);
  });

  test("shows the page between its neighbours in the middle", () => {
    expect(pageItems(3, 10)).toEqual([0, "gap", 2, 3, 4, "gap", 9]);
    expect(pageItems(6, 10)).toEqual([0, "gap", 5, 6, 7, "gap", 9]);
  });

  test("six pages already leave a gap", () => {
    expect(pageItems(0, 6)).toEqual([0, 1, 2, 3, "gap", 5]);
    expect(pageItems(3, 6)).toEqual([0, "gap", 2, 3, 4, 5]);
  });
});
