import { describe, expect, test } from "vitest";
import type { Instance } from "./instances";
import {
  choiceOf,
  contentPreferences,
  DEFAULT_CONTENT,
  firstSite,
  hiddenPages,
  offeredSites,
  ownersOf,
  setAsideText,
  switchText,
  typedText,
  type ContentPreferences,
} from "./settings";

const ALL_SHOWN = {
  serversShown: true,
  savesShown: true,
  screenshotsShown: true,
  schematicsShown: true,
};

const ALL_SOURCES = {
  curseforgeShown: true,
  modrinthShown: true,
  createringtonPacksShown: true,
  defaultSite: "curseforge",
  updateReleases: "beta",
} as const;

describe("contentPreferences", () => {
  test("offers everything before the settings are read", () => {
    expect(contentPreferences(null)).toBe(DEFAULT_CONTENT);
  });

  test("lists the sites the player kept, in a fixed order", () => {
    expect(contentPreferences(ALL_SOURCES)).toEqual({
      sites: ["curseforge", "modrinth"],
      createrington: true,
      defaultSite: "curseforge",
    });
    expect(
      contentPreferences({
        ...ALL_SOURCES,
        curseforgeShown: false,
        createringtonPacksShown: false,
        defaultSite: "modrinth",
      }),
    ).toEqual({
      sites: ["modrinth"],
      createrington: false,
      defaultSite: "modrinth",
    });
  });

  test("keeps both sites when a stored file hides both", () => {
    expect(
      contentPreferences({
        ...ALL_SOURCES,
        curseforgeShown: false,
        modrinthShown: false,
      }).sites,
    ).toEqual(["curseforge", "modrinth"]);
  });
});

describe("firstSite", () => {
  const content = (
    sites: ContentPreferences["sites"],
    defaultSite: ContentPreferences["defaultSite"],
  ): ContentPreferences => ({ ...DEFAULT_CONTENT, sites, defaultSite });

  test("opens on the default site when it is shown and open", () => {
    expect(
      firstSite(content(["curseforge", "modrinth"], "modrinth"), null),
    ).toBe("modrinth");
  });

  test("falls back to the first open site", () => {
    expect(
      firstSite(
        content(["curseforge", "modrinth"], "curseforge"),
        "curseforge",
      ),
    ).toBe("modrinth");
    expect(firstSite(content(["modrinth"], "curseforge"), null)).toBe(
      "modrinth",
    );
  });

  test("a blocked site gives way to a hidden one rather than to nothing", () => {
    expect(firstSite(content(["curseforge"], "curseforge"), "curseforge")).toBe(
      "modrinth",
    );
  });
});

describe("offeredSites", () => {
  test("offers the shown sites while one of them is open", () => {
    expect(
      offeredSites({ ...DEFAULT_CONTENT, sites: ["curseforge"] }, null),
    ).toEqual(["curseforge"]);
    expect(
      offeredSites(
        { ...DEFAULT_CONTENT, sites: ["curseforge", "modrinth"] },
        "curseforge",
      ),
    ).toEqual(["curseforge", "modrinth"]);
  });

  test("offers the other site when every shown one is blocked", () => {
    expect(
      offeredSites({ ...DEFAULT_CONTENT, sites: ["curseforge"] }, "curseforge"),
    ).toEqual(["modrinth"]);
  });
});

describe("hiddenPages", () => {
  test("hides nothing before the settings are read", () => {
    expect(hiddenPages(null)).toEqual([]);
  });

  test("hides the pages the player switched off", () => {
    expect(hiddenPages(ALL_SHOWN)).toEqual([]);
    expect(
      hiddenPages({
        ...ALL_SHOWN,
        serversShown: false,
        schematicsShown: false,
      }),
    ).toEqual(["servers", "schematics"]);
  });
});

describe("choiceOf", () => {
  test("no value of its own takes the launcher's", () => {
    expect(choiceOf(null)).toEqual({ kind: "launcher" });
  });

  test("a value of its own travels as the value, also when it is off, zero or empty", () => {
    expect(choiceOf(6144)).toEqual({ kind: "custom", value: 6144 });
    expect(choiceOf(false)).toEqual({ kind: "custom", value: false });
    expect(choiceOf(0)).toEqual({ kind: "custom", value: 0 });
    expect(choiceOf("")).toEqual({ kind: "custom", value: "" });
    expect(choiceOf({ width: 1280, height: 720 })).toEqual({
      kind: "custom",
      value: { width: 1280, height: 720 },
    });
  });
});

describe("ownersOf", () => {
  const instance = { id: "a1b2", name: "All the Mods" } as Instance;

  test("is nothing until the overrides are read", () => {
    expect(ownersOf(undefined, String)).toBeNull();
  });

  test("names every instance with its value as the row shows it", () => {
    expect(ownersOf([{ instance, value: true }], switchText)).toEqual([
      { instance, value: "On" },
    ]);
    expect(
      ownersOf(
        [
          { instance, value: "" },
          { instance, value: "-XX:+UseZGC" },
        ],
        typedText,
      ),
    ).toEqual([
      { instance, value: "None" },
      { instance, value: "-XX:+UseZGC" },
    ]);
    expect(ownersOf([], switchText)).toEqual([]);
  });
});

describe("setAsideText", () => {
  test("says the defaults apply and where the unreadable file was kept", () => {
    expect(setAsideText("settings.broken.json")).toBe(
      "The launcher settings could not be read, so the defaults apply. The old file is kept as settings.broken.json.",
    );
  });
});
