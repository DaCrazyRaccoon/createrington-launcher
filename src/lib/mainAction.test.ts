import { describe, expect, test } from "vitest";
import type { InstallStatus } from "./install";
import {
  locksContent,
  statusProgress,
  type Activity,
  type Purpose,
} from "./mainAction";

function installing(purpose: Purpose | null): Activity {
  return {
    status: "installing",
    purpose,
    current: null,
    joined: purpose === null || purpose === "content",
    watchedMs: 0,
  };
}

describe("locksContent", () => {
  test("an idle modpack takes content changes", () => {
    expect(locksContent({ status: "idle" })).toBe(false);
  });

  test("a content download leaves the page open, changes wait their turn", () => {
    expect(locksContent(installing("content"))).toBe(false);
  });

  const PACK_RUNS: (Purpose | null)[] = [
    "install",
    "update",
    "play",
    "repair",
    "remove",
    null,
  ];

  test.each(PACK_RUNS)("a run of the pack itself (%s) locks", (purpose) => {
    expect(locksContent(installing(purpose))).toBe(true);
  });

  test("a running game locks", () => {
    expect(locksContent({ status: "playing", joined: false })).toBe(true);
    expect(locksContent({ status: "playing", joined: true })).toBe(true);
  });
});

describe("statusProgress", () => {
  function status(waiting: InstallStatus["waiting"]): InstallStatus {
    return {
      running: true,
      step: "java",
      waiting,
      cancellable: true,
      progress: { done: 5, total: 10 },
    };
  }

  test("a run that waits says whose install it waits for", () => {
    expect(statusProgress(status("modpack"))).toEqual({
      label: "Waiting for another modpack to finish",
      done: 0,
      total: 0,
    });
    expect(statusProgress(status("launcher")).label).toBe(
      "Waiting for another launcher to finish",
    );
  });

  test("a run that waits for nobody shows its step", () => {
    expect(statusProgress(status(null))).toEqual({
      label: "Downloading...",
      done: 5,
      total: 10,
    });
  });
});
