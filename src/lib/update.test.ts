import { describe, expect, test } from "vitest";
import {
  failureOf,
  isBusy,
  isDownloaded,
  isDownloadOffered,
  isInstalling,
  isSaving,
  offerOf,
  progressOf,
  savedLine,
  screenOf,
  updatePercent,
  updateProgressLine,
  type AvailableUpdate,
  type UpdateStanding,
} from "./update";

const HALF = { downloaded: 5_000_000, total: 10_000_000, whole: false };

const OFFERED: AvailableUpdate = {
  version: "0.5.1",
  manual: false,
  state: { status: "offered" },
};

const INSTALLING: AvailableUpdate = {
  ...OFFERED,
  state: { status: "installing", progress: HALF },
};

const FAILED: AvailableUpdate = {
  ...OFFERED,
  state: { status: "failed", error: "No space left.", downloadHelps: true },
};

const UNSAFE: AvailableUpdate = {
  ...OFFERED,
  state: { status: "failed", error: "Not safe.", downloadHelps: false },
};

const SAVING: AvailableUpdate = {
  ...OFFERED,
  state: { status: "saving", progress: HALF },
};

const SAVED: AvailableUpdate = {
  ...OFFERED,
  state: { status: "saved", folder: "/home/player/Downloads" },
};

function standing(change: Partial<UpdateStanding> = {}): UpdateStanding {
  return { available: OFFERED, required: false, holding: false, ...change };
}

describe("the state of an available update", () => {
  test("only an installing update installs and has a download to show", () => {
    expect(isInstalling(INSTALLING)).toBe(true);
    expect(progressOf(INSTALLING)).toBe(HALF);
    for (const other of [OFFERED, FAILED, SAVED, null]) {
      expect(isInstalling(other)).toBe(false);
      expect(progressOf(other)).toBeNull();
    }
  });

  test("an update that is saved for the player is busy and has a download to show, but does not install", () => {
    expect(isSaving(SAVING)).toBe(true);
    expect(isInstalling(SAVING)).toBe(false);
    expect(progressOf(SAVING)).toBe(HALF);
    expect(isBusy(SAVING)).toBe(true);
    expect(isBusy(INSTALLING)).toBe(true);
    for (const other of [OFFERED, FAILED, SAVED, null]) {
      expect(isSaving(other)).toBe(false);
      expect(isBusy(other)).toBe(false);
    }
  });

  test("a failed update is offered as a download unless it failed its safety check", () => {
    expect(isDownloadOffered(FAILED)).toBe(true);
    for (const other of [UNSAFE, OFFERED, INSTALLING, SAVING, SAVED, null]) {
      expect(isDownloadOffered(other)).toBe(false);
    }
  });

  test("a saved update says where it is and what to do with it", () => {
    expect(savedLine(SAVED)).toBe(
      "The installer is in /home/player/Downloads. Run it to update.",
    );
    expect(savedLine({ ...SAVED, manual: true })).toBe(
      "The package is in /home/player/Downloads. Install it over this launcher.",
    );
    for (const other of [OFFERED, INSTALLING, SAVING, FAILED, null]) {
      expect(savedLine(other)).toBeNull();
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
    expect(
      updateProgressLine({ downloaded: 5_000_000, total: null, whole: false }),
    ).toBe("5 MB");
    expect(
      updateProgressLine({
        downloaded: 10_000_000,
        total: 10_000_000,
        whole: true,
      }),
    ).toBe("Installing the update");
  });

  test("a download that is saved for the player ends in saving", () => {
    expect(updateProgressLine(HALF, true)).toBe("5 of 10 MB");
    expect(
      updateProgressLine(
        { downloaded: 10_000_000, total: 10_000_000, whole: true },
        true,
      ),
    ).toBe("Saving the update");
  });

  test("a download is whole when Rust says so, whatever its size is said to be", () => {
    const unsized = { downloaded: 10_000_000, total: null, whole: true };
    const unchecked = {
      downloaded: 10_000_000,
      total: 10_000_000,
      whole: false,
    };
    expect(isDownloaded(unsized)).toBe(true);
    expect(updateProgressLine(unsized)).toBe("Installing the update");
    expect(updatePercent(unsized)).toBe(100);
    expect(isDownloaded(unchecked)).toBe(false);
    expect(updateProgressLine(unchecked)).toBe("10 of 10 MB");
    expect(isDownloaded(null)).toBe(false);
    expect(isDownloaded(HALF)).toBe(false);
    expect(
      isDownloaded({ downloaded: 5_000_000, total: null, whole: false }),
    ).toBe(false);
    expect(
      isDownloaded({ downloaded: 10_000_000, total: 10_000_000, whole: true }),
    ).toBe(true);
  });

  test("a download of unknown size has no share", () => {
    expect(updatePercent(HALF)).toBe(50);
    expect(
      updatePercent({ downloaded: 5_000_000, total: null, whole: false }),
    ).toBe(0);
    expect(updatePercent(null)).toBe(0);
  });
});
