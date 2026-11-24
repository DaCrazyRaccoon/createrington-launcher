import { describe, expect, test } from "vitest";
import {
  changedPart,
  hasChanges,
  isSwitchOnly,
  releaseDate,
} from "./changelog";
import type { PackChange, PackChangelog } from "./releases";

function change(label: string, previousLabel: string | null): PackChange {
  return {
    projectId: 1,
    name: "Sodium",
    url: null,
    iconUrl: null,
    label,
    previousLabel,
    disabled: false,
  };
}

function changelog(lists: Partial<PackChangelog>): PackChangelog {
  return {
    previousVersion: "1.0.0",
    added: [],
    updated: [],
    removed: [],
    notes: null,
    ...lists,
  };
}

describe("changedPart", () => {
  test("drops the words both labels start with", () => {
    expect(changedPart("sodium-0.5.8", "sodium-0.5.11")).toEqual([
      "0.5.8",
      "0.5.11",
    ]);
    expect(changedPart("Create 1.21.1 6.0.4", "Create 1.21.1 6.0.6")).toEqual([
      "6.0.4",
      "6.0.6",
    ]);
  });

  test("cuts at the last separator before the difference, whichever it is", () => {
    expect(changedPart("jei_19+1", "jei_19+2")).toEqual(["1", "2"]);
    expect(changedPart("mod-1.0", "mod-1.0.1")).toEqual(["1.0", "1.0.1"]);
  });

  test("keeps both labels whole when they share no word", () => {
    expect(changedPart("1.0.0", "2.0.0")).toEqual(["1.0.0", "2.0.0"]);
    expect(changedPart("abc1", "abc2")).toEqual(["abc1", "abc2"]);
  });

  test("keeps both labels whole when the cut would leave one of them empty", () => {
    expect(changedPart("mod-", "mod-2")).toEqual(["mod-", "mod-2"]);
  });
});

describe("isSwitchOnly", () => {
  test("is true when a file only went between enabled and disabled", () => {
    expect(isSwitchOnly(change("Disabled", "Enabled"))).toBe(true);
    expect(isSwitchOnly(change("Enabled", "Disabled"))).toBe(true);
  });

  test("is false for a change of version and for a file with nothing before", () => {
    expect(isSwitchOnly(change("0.5.11", "0.5.8"))).toBe(false);
    expect(isSwitchOnly(change("Disabled", "0.5.8"))).toBe(false);
    expect(isSwitchOnly(change("Enabled", null))).toBe(false);
  });
});

describe("hasChanges", () => {
  test("is true as soon as one list has an entry", () => {
    const one = [change("1", null)];
    expect(hasChanges(changelog({ added: one }))).toBe(true);
    expect(hasChanges(changelog({ updated: one }))).toBe(true);
    expect(hasChanges(changelog({ removed: one }))).toBe(true);
  });

  test("is false for a release that only has notes", () => {
    expect(hasChanges(changelog({ notes: "Fixes" }))).toBe(false);
  });
});

describe("releaseDate", () => {
  test("reads the moment the release came out", () => {
    expect(releaseDate("2026-10-31T12:00:00Z")?.getTime()).toBe(
      Date.UTC(2026, 9, 31, 12),
    );
  });

  test("is nothing without a date or with one that cannot be read", () => {
    expect(releaseDate(null)).toBeNull();
    expect(releaseDate("")).toBeNull();
    expect(releaseDate("soon")).toBeNull();
  });
});
