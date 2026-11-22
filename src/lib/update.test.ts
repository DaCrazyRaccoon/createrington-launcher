import { describe, expect, test } from "vitest";
import {
  failureOf,
  isInstalling,
  offerOf,
  progressOf,
  screenOf,
  updatePercent,
  updateProgressLine,
  type AvailableUpdate,
  type UpdateStanding,
} from "./update";

const HALF = { downloaded: 5_000_000, total: 10_000_000 };

const OFFERED: AvailableUpdate = {
  version: "0.5.1",
  downloadUrl: "https://maven.example/launcher.exe",
  manual: false,
  state: { status: "offered" },
};

const INSTALLING: AvailableUpdate = {
  ...OFFERED,
  state: { status: "installing", progress: HALF },
};

const FAILED: AvailableUpdate = {
  ...OFFERED,
  state: { status: "failed", error: "No space left." },
};

function standing(change: Partial<UpdateStanding> = {}): UpdateStanding {
  return { available: OFFERED, required: false, holding: false, ...change };
}

describe("the state of an available update", () => {
  test("only an installing update installs and has a download to show", () => {
    expect(isInstalling(INSTALLING)).toBe(true);
    expect(progressOf(INSTALLING)).toBe(HALF);
    for (const other of [OFFERED, FAILED, null]) {
      expect(isInstalling(other)).toBe(false);
      expect(progressOf(other)).toBeNull();
    }
  });

  test("only a failed update has a failure to read", () => {
    expect(failureOf(FAILED)).toBe("No space left.");
    expect(failureOf(OFFERED)).toBeNull();
    expect(failureOf(INSTALLING)).toBeNull();
    expect(failureOf(null)).toBeNull();
  });
});

describe("offerOf", () => {
  test("offers what is available, in whatever state it is", () => {
    expect(offerOf(standing())).toBe(OFFERED);
    expect(offerOf(standing({ available: FAILED }))).toBe(FAILED);
    expect(offerOf(standing({ available: null }))).toBeNull();
  });

  test("offers nothing while the update is required or the start waits for it", () => {
    expect(offerOf(standing({ required: true }))).toBeNull();
    expect(offerOf(standing({ holding: true }))).toBeNull();
  });
});

describe("screenOf", () => {
  test("a required update takes the whole window, whatever else holds", () => {
    expect(screenOf(standing({ required: true }))).toEqual({
      kind: "required",
    });
    const both = standing({ required: true, holding: true });
    expect(screenOf(both)).toEqual({ kind: "required" });
  });

  test("an update that installs at the start shows its download", () => {
    const starting = standing({ available: INSTALLING, holding: true });
    expect(screenOf(starting)).toEqual({
      kind: "updating",
      version: "0.5.1",
      progress: HALF,
    });
  });

  test("the start screen stays while the first check is out", () => {
    expect(screenOf(standing({ holding: true }))).toEqual({ kind: "start" });
    const nothing = standing({ available: null, holding: true });
    expect(screenOf(nothing)).toEqual({ kind: "start" });
  });

  test("an update the player started later leaves the window alone", () => {
    expect(screenOf(standing({ available: INSTALLING }))).toBeNull();
    expect(screenOf(standing())).toBeNull();
  });
});

describe("the download of an update in words", () => {
  test("counts megabytes until the download is whole, then installs", () => {
    expect(updateProgressLine(null)).toBe("Starting the download");
    expect(updateProgressLine(HALF)).toBe("5 of 10 MB");
    expect(updateProgressLine({ downloaded: 5_000_000, total: null })).toBe(
      "5 MB",
    );
    expect(
      updateProgressLine({ downloaded: 10_000_000, total: 10_000_000 }),
    ).toBe("Installing the update");
  });

  test("a download of unknown size has no share", () => {
    expect(updatePercent(HALF)).toBe(50);
    expect(updatePercent({ downloaded: 5_000_000, total: null })).toBe(0);
    expect(updatePercent(null)).toBe(0);
  });
});
