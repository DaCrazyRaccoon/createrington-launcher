import { describe, expect, test } from "vitest";
import {
  canGoBack,
  canGoForward,
  current,
  historyOf,
  visited,
  wentBack,
  wentForward,
  type History,
} from "./history";

function walked(...pages: string[]): History<string> {
  const [first, ...rest] = pages;
  return rest.reduce(
    (history, page) => visited(history, page),
    historyOf(first),
  );
}

describe("a history", () => {
  test("starts on its first entry with nowhere to go", () => {
    const history = historyOf("library");

    expect(current(history)).toBe("library");
    expect(canGoBack(history)).toBe(false);
    expect(canGoForward(history)).toBe(false);
  });

  test("a visit moves on to the new entry and can be gone back from", () => {
    const history = walked("library", "overview");

    expect(current(history)).toBe("overview");
    expect(history.entries).toEqual(["library", "overview"]);
    expect(canGoBack(history)).toBe(true);
    expect(canGoForward(history)).toBe(false);
  });

  test("a visit to the entry it is on changes nothing", () => {
    const history = walked("library", "overview");

    expect(visited(history, "overview")).toBe(history);
  });

  test("what counts as the same entry is the caller's to say", () => {
    const history = historyOf({ page: "overview", instance: "a" });
    const samePage = (
      one: { page: string },
      other: { page: string },
    ): boolean => one.page === other.page;

    const other = { page: "overview", instance: "b" };
    expect(visited(history, other, samePage)).toBe(history);
    expect(visited(history, other).entries).toHaveLength(2);
  });

  test("going back and forward moves along the entries without losing any", () => {
    const history = walked("library", "overview", "contents");

    const back = wentBack(history);
    expect(current(back)).toBe("overview");
    expect(canGoForward(back)).toBe(true);
    expect(current(wentBack(back))).toBe("library");
    expect(current(wentForward(back))).toBe("contents");
    expect(back.entries).toEqual(["library", "overview", "contents"]);
  });

  test("going back at the start and forward at the end stays where it is", () => {
    const start = historyOf("library");
    expect(wentBack(start)).toBe(start);

    const end = walked("library", "overview");
    expect(wentForward(end)).toBe(end);
  });

  test("a visit after going back drops the entries that were ahead", () => {
    const back = wentBack(wentBack(walked("library", "overview", "contents")));

    const branched = visited(back, "servers");

    expect(branched.entries).toEqual(["library", "servers"]);
    expect(current(branched)).toBe("servers");
    expect(canGoForward(branched)).toBe(false);
  });
});
