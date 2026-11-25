import { describe, expect, test, vi } from "vitest";
import type { Instance } from "./instances";
import { invoke } from "./invoke";
import {
  byName,
  byRecentPlay,
  getOpening,
  newestPlays,
  shownAfter,
  sorted,
  withPlayStart,
  startView,
  statusTone,
} from "./library";

vi.mock("./invoke", () => ({ invoke: vi.fn() }));

function instance(id: string, name: string): Instance {
  return {
    id,
    name,
    origin: { source: "createrington", slug: id },
    createdAt: 0,
    project: null,
  };
}

const createrington = instance("a", "Createrington");
const testPack = instance("b", "Createrington Test");
const atm = instance("c", "All the Mods 10");

const LAST_B = { kind: "instance", id: "b" } as const;
const LIBRARY = { kind: "library" } as const;

describe("startView", () => {
  test("opens the instance that was open when the launcher closed", () => {
    expect(
      startView([createrington, testPack], { last: LAST_B, library: false }),
    ).toEqual({ instance: testPack, library: false });
  });

  test("opens the Library in front of that instance when the player starts there", () => {
    expect(
      startView([createrington, testPack], { last: LAST_B, library: true }),
    ).toEqual({ instance: testPack, library: true });
  });

  test("opens the Library when that instance is gone", () => {
    expect(
      startView([createrington, atm], { last: LAST_B, library: false }),
    ).toEqual({ instance: atm, library: true });
  });

  test("opens the Library on a first start", () => {
    expect(
      startView([createrington], { last: LIBRARY, library: true }),
    ).toEqual({
      instance: createrington,
      library: true,
    });
  });

  test("has nothing to open without instances", () => {
    expect(startView([], { last: LIBRARY, library: true })).toBeNull();
  });
});

describe("shownAfter", () => {
  test("keeps the shown instance while it is still listed", () => {
    expect(shownAfter(testPack, [atm, createrington, testPack])).toBe(testPack);
  });

  test("follows the listed description of the shown instance", () => {
    const described = {
      ...testPack,
      project: { name: "Test", summary: null, iconUrl: null, url: "x" },
    };
    expect(shownAfter(testPack, [createrington, described])).toBe(described);
  });

  test("takes the first by name once the shown instance is gone", () => {
    expect(shownAfter(testPack, [createrington, atm])).toBe(atm);
    expect(shownAfter(null, [createrington, atm])).toBe(atm);
  });

  test("has nothing to show without instances", () => {
    expect(shownAfter(testPack, [])).toBeNull();
  });
});

describe("byName", () => {
  test("sorts by name without regard to case", () => {
    const names = byName([
      testPack,
      instance("d", "vanilla 1.21.8"),
      atm,
      createrington,
    ]).map((item) => item.name);
    expect(names).toEqual([
      "All the Mods 10",
      "Createrington",
      "Createrington Test",
      "vanilla 1.21.8",
    ]);
  });
});

describe("sorted", () => {
  const played = [
    { name: "Createrington", lastPlayed: 100 },
    { name: "all the Mods 10", lastPlayed: null },
    { name: "Createrington Test", lastPlayed: 300 },
    { name: "Better MC", lastPlayed: null },
  ];

  test("puts the most recently played first and the never played after, by name", () => {
    expect(sorted(played, "recent").map((item) => item.name)).toEqual([
      "Createrington Test",
      "Createrington",
      "all the Mods 10",
      "Better MC",
    ]);
  });

  test("sorts by name alone when asked to", () => {
    expect(sorted(played, "name").map((item) => item.name)).toEqual([
      "all the Mods 10",
      "Better MC",
      "Createrington",
      "Createrington Test",
    ]);
  });
});

describe("newestPlays", () => {
  test("keeps the later start of each instance and the instances only one side knows", () => {
    expect(newestPlays({ a: 500, b: 100 }, { a: 300, b: 200, c: 50 })).toEqual({
      a: 500,
      b: 200,
      c: 50,
    });
  });
});

describe("withPlayStart", () => {
  test("notes a start in whole seconds and never moves a later one back", () => {
    expect(withPlayStart({ a: 100 }, "a", 2_500)).toEqual({ a: 100 });
    expect(withPlayStart({ a: 1 }, "a", 2_500)).toEqual({ a: 2 });
    expect(withPlayStart({}, "b", 7_999)).toEqual({ b: 7 });
  });
});

describe("byRecentPlay", () => {
  test("lists instances played at the same moment by name and leaves the given list as it was", () => {
    const played = [
      { name: "Createrington", lastPlayed: 300 },
      { name: "All the Mods 10", lastPlayed: 300 },
      { name: "Better MC", lastPlayed: 500 },
    ];
    const given = [...played];

    expect(byRecentPlay(played).map((item) => item.name)).toEqual([
      "Better MC",
      "All the Mods 10",
      "Createrington",
    ]);
    expect(played).toEqual(given);
  });
});

describe("statusTone", () => {
  test("an instance that can be played is ready", () => {
    expect(statusTone("play", false)).toBe("ready");
  });

  test("an instance that is not installed is missing", () => {
    expect(statusTone("install", false)).toBe("missing");
  });

  test("a run, an update and a newer version on the site all read as busy", () => {
    expect(statusTone("play", true)).toBe("busy");
    expect(statusTone("install", true)).toBe("busy");
    expect(statusTone("update", false)).toBe("busy");
    expect(statusTone("play", false, true)).toBe("busy");
  });
});

describe("getOpening", () => {
  test("is what the launcher remembers of the last view", async () => {
    const remembered = { last: LAST_B, library: false };
    vi.mocked(invoke).mockResolvedValue(remembered);

    await expect(getOpening()).resolves.toEqual(remembered);
    expect(invoke).toHaveBeenCalledWith("view_opening_get");
  });

  test("opens the Library when the last view cannot be read", async () => {
    vi.mocked(invoke).mockRejectedValue({ kind: "io", message: "Unreadable." });

    await expect(getOpening()).resolves.toEqual({
      last: LIBRARY,
      library: true,
    });
  });
});
