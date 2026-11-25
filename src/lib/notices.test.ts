import { afterEach, describe, expect, test, vi } from "vitest";
import type { LauncherValues } from "./generated/LauncherValues";
import {
  setWantedNotices,
  wantedNotices,
  wantsNotice,
  type Notice,
  type WantedNotices,
} from "./notices";

vi.mock("./invoke", () => ({ invoke: vi.fn() }));

const EVERY: Notice[] = ["finished", "update", "crash", "failure"];

function stored(switches: Partial<LauncherValues>): LauncherValues {
  return {
    finishedNotifications: false,
    updateNotifications: false,
    crashNotifications: false,
    failureNotifications: false,
    ...switches,
  } as LauncherValues;
}

function wanting(notices: Notice[]): WantedNotices {
  return {
    finished: notices.includes("finished"),
    update: notices.includes("update"),
    crash: notices.includes("crash"),
    failure: notices.includes("failure"),
  };
}

afterEach(() => {
  setWantedNotices(wanting(EVERY));
});

describe("wantedNotices", () => {
  test.each([
    ["finishedNotifications", "finished"],
    ["updateNotifications", "update"],
    ["crashNotifications", "crash"],
    ["failureNotifications", "failure"],
  ] as const)("the switch %s wants the %s notice", (field, notice) => {
    expect(wantedNotices(stored({ [field]: true }))).toEqual(wanting([notice]));
  });
});

describe("wantsNotice", () => {
  test("wants every notice until the settings are read", () => {
    expect(EVERY.map(wantsNotice)).toEqual([true, true, true, true]);
  });

  test("follows what the settings were last said to want", () => {
    setWantedNotices(wanting(["crash"]));

    expect(wantsNotice("crash")).toBe(true);
    expect(wantsNotice("finished")).toBe(false);
    expect(wantsNotice("update")).toBe(false);
    expect(wantsNotice("failure")).toBe(false);
  });
});
