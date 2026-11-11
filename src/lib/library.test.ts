import { describe, expect, test } from "vitest";
import type { Instance } from "./instances";
import {
  byName,
  gameLine,
  nameMatches,
  newestPlays,
  shownAfter,
  sorted,
  withPlayStart,
  startView,
} from "./library";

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

describe("gameLine", () => {
  test("names the loader and the Minecraft version", () => {
    expect(
      gameLine({
        minecraftVersion: "1.21.1",
        loader: "neoforge",
        loaderVersion: "21.1.249",
      }),
    ).toBe("NeoForge 1.21.1");
    expect(
      gameLine({
        minecraftVersion: "1.19.4",
        loader: "fabric",
        loaderVersion: "0.16.5",
      }),
    ).toBe("Fabric 1.19.4");
    expect(
      gameLine({
        minecraftVersion: "1.20.1",
        loader: "forge",
        loaderVersion: "47.4.0",
      }),
    ).toBe("Forge 1.20.1");
    expect(
      gameLine({
        minecraftVersion: "1.20.1",
        loader: "quilt",
        loaderVersion: "0.29.2",
      }),
    ).toBe("Quilt 1.20.1");
  });

  test("names Minecraft for a loader the launcher does not know", () => {
    expect(
      gameLine({
        minecraftVersion: "1.21.1",
        loader: null,
        loaderVersion: null,
      }),
    ).toBe("Minecraft 1.21.1");
  });

  test("is empty while nothing is known", () => {
    expect(gameLine(null)).toBeNull();
  });
});

describe("nameMatches", () => {
  test("finds a part of the name in any case", () => {
    expect(nameMatches("Createrington Test", "  test ")).toBe(true);
    expect(nameMatches("Createrington", "mods")).toBe(false);
    expect(nameMatches("Createrington", "")).toBe(true);
  });
});
