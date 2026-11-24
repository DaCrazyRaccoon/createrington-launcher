import { describe, expect, test, vi } from "vitest";
import {
  activeFilters,
  categoryGroups,
  contentKey,
  detailProjectOf,
  fileVersion,
  filtersFor,
  isManual,
  isReplaceable,
  NO_NARROWING,
  pathKey,
  replacedFileOf,
  resultCount,
  searchQueryOf,
  siteOf,
  twinKeys,
  type ContentFile,
  type ContentOrigin,
  type ContentRow,
} from ".";

vi.mock("../invoke", () => ({ invoke: vi.fn() }));

function siteFile(
  fileName: string,
  displayName: string,
  version: string | null,
): ContentFile {
  return {
    source: "modrinth",
    projectId: "aOOJ2mte",
    id: "bf2aWUzR",
    fileName,
    size: 1,
    sha1: "0".repeat(40),
    pageUrl: "https://modrinth.com/modpack/optimized-fps",
    download: { servedBy: "manual", url: null },
    displayName,
    version,
    releaseType: "release",
    publishedAt: null,
    gameVersions: ["1.20.1"],
    loaders: ["forge"],
    dependencies: [],
    downloads: null,
    changelog: null,
  };
}

describe("fileVersion", () => {
  test("the site's version number comes first", () => {
    const file = siteFile(
      "Optimized fps 1.20.1.mrpack",
      "Optimized fps 1.20.1 2.4.10",
      "2.4.10",
    );
    expect(fileVersion(file, "Optimized fps", null)).toBe("2.4.10");
  });

  test("a version number with the loader and game in it is cleaned like a file name", () => {
    const file = siteFile(
      "sodium-neoforge-0.8.13+mc1.21.1.jar",
      "Sodium 0.8.13 for NeoForge 1.21.1",
      "mc1.21.1-0.8.13-neoforge",
    );
    expect(
      fileVersion(file, "Sodium", { minecraftVersion: "1.21.1", loader: null }),
    ).toBe("0.8.13");
  });

  test("without a version number the file name is read, then the display name", () => {
    expect(
      fileVersion(
        siteFile(
          "Optimized fps 1.20.1 2.4.9.mrpack",
          "Optimized fps 2.4.9",
          null,
        ),
        "Optimized fps",
        null,
      ),
    ).toBe("Optimized fps 2.4.9");
    expect(
      fileVersion(
        siteFile("pack-2.1.0.zip", "Nomads 2.1.0", null),
        "pack",
        null,
      ),
    ).toBe("2.1.0");
  });
});

function item(path: string): ContentRow {
  const enabled = !path.endsWith(".disabled");
  const [folder, file] = path.split("/");
  return {
    folder: folder as ContentRow["folder"],
    kind: "file",
    name: enabled ? file : file.slice(0, -".disabled".length),
    path,
    size: 1,
    enabled,
    origin: { origin: "by-hand" },
    title: file,
    version: null,
    author: null,
    summary: null,
    iconUrl: null,
    logo: null,
    logoUrl: null,
    pageUrl: null,
  };
}

describe("pathKey", () => {
  const PATHS: [string, string][] = [
    ["mods/create.jar", "mods/create.jar"],
    ["mods/create.jar.disabled", "mods/create.jar"],
    ["resourcepacks/fresh.zip.disabled", "resourcepacks/fresh.zip"],
    ["mods/disabled.jar", "mods/disabled.jar"],
    ["mods/a.disabled.jar", "mods/a.disabled.jar"],
    ["mods/a.jar.disabled.disabled", "mods/a.jar.disabled"],
  ];

  test.each(PATHS)("%s is %s", (path, key) => {
    expect(pathKey(path)).toBe(key);
  });
});

describe("filtersFor", () => {
  const narrowing = {
    ...NO_NARROWING,
    categories: ["optimization"],
    environment: "client" as const,
    loader: "fabric",
    minecraftVersion: "1.21.1",
  };

  test("sends what the player picked with the sort, and counts the picks", () => {
    const sent = filtersFor(narrowing, "newest");
    expect(sent).toEqual({ ...narrowing, sort: "newest" });
    expect(sent.categories).not.toBe(narrowing.categories);
    expect(activeFilters(sent)).toBe(4);
    expect(activeFilters(filtersFor(NO_NARROWING, null))).toBe(0);
  });
});

describe("resultCount", () => {
  test("a count that reaches where the site stops counting means that many or more", () => {
    expect(resultCount(9_999, 10_000)).toBe("9,999");
    expect(resultCount(10_000, 10_000)).toBe("10,000+");
    expect(resultCount(48_211, null)).toBe("48,211");
  });
});

describe("twinKeys", () => {
  test("names the files that exist both switched on and off", () => {
    const items = [
      item("mods/a.jar"),
      item("mods/a.jar.disabled"),
      item("mods/b.jar.disabled"),
      item("mods/c.jar"),
      item("resourcepacks/a.jar"),
    ];
    expect([...twinKeys(items)]).toEqual(["mods/a.jar"]);
  });

  test("is empty for a folder without twins", () => {
    expect(
      twinKeys([item("mods/a.jar"), item("mods/b.jar.disabled")]).size,
    ).toBe(0);
  });
});

describe("contentKey", () => {
  const twins = twinKeys([item("mods/a.jar"), item("mods/a.jar.disabled")]);

  test("stays the same through a switch", () => {
    expect(contentKey("mods/b.jar", twins)).toBe("mods/b.jar");
    expect(contentKey("mods/b.jar.disabled", twins)).toBe("mods/b.jar");
  });

  test("keeps twins apart", () => {
    expect(contentKey("mods/a.jar", twins)).toBe("mods/a.jar");
    expect(contentKey("mods/a.jar.disabled", twins)).toBe(
      "mods/a.jar.disabled",
    );
  });
});

describe("replacedFileOf", () => {
  const planned = (replaces: string | null) =>
    replacedFileOf({
      file: { fileName: "jade-2.jar" } as ContentFile,
      replaces,
    });

  test("names the installed file a planned one takes the place of", () => {
    expect(planned("mods/jade-1.jar")).toBe("jade-1.jar");
    expect(planned("mods/jade-1.jar.disabled")).toBe("jade-1.jar");
  });

  test("names nothing when nothing is replaced", () => {
    expect(planned(null)).toBeNull();
  });

  test("names nothing when the installed file is the planned one", () => {
    expect(planned("mods/jade-2.jar")).toBeNull();
    expect(planned("mods/jade-2.jar.disabled")).toBeNull();
  });
});

describe("categoryGroups", () => {
  const category = (id: string, parentId: string | null = null) => ({
    id,
    name: id,
    parentId,
  });

  test("keeps every category with the ones under it", () => {
    const groups = categoryGroups([
      category("adventure"),
      category("technology"),
      category("energy", "technology"),
      category("cables", "energy"),
      category("world"),
      category("biomes", "world"),
    ]);
    expect(groups.map((group) => group.map((found) => found.id))).toEqual([
      ["adventure"],
      ["technology", "energy", "cables"],
      ["world", "biomes"],
    ]);
  });

  test("starts a group when the list opens with a nested one", () => {
    expect(categoryGroups([category("energy", "technology")])).toEqual([
      [category("energy", "technology")],
    ]);
    expect(categoryGroups([])).toEqual([]);
  });
});

describe("siteOf and detailProjectOf", () => {
  const ofPack = (
    projectId: number | null,
    matched?: Extract<ContentOrigin, { origin: "pack" }>["matched"],
  ): ContentRow => ({
    ...item("mods/sodium.jar"),
    origin: { origin: "pack", fileId: null, projectId, source: null, matched },
  });

  test("a pack file the app named is CurseForge's", () => {
    const shown = ofPack(238222);
    expect(siteOf(shown)).toBe("curseforge");
    expect(detailProjectOf(shown)?.id).toBe("238222");
  });

  test("a pack file listed by hash is the project its hash matched", () => {
    const shown = ofPack(null, {
      source: "modrinth",
      projectId: "AANobbMI",
      fileId: "mc1.21.1-0.6.0",
    });
    expect(siteOf(shown)).toBe("modrinth");
    expect(detailProjectOf(shown)).toMatchObject({
      source: "modrinth",
      id: "AANobbMI",
    });
  });

  test("a pack file nobody matched has no project", () => {
    expect(siteOf(ofPack(null))).toBeNull();
    expect(detailProjectOf(ofPack(null))).toBeNull();
  });
});

describe("searchQueryOf", () => {
  test("one character is not a search", () => {
    expect(searchQueryOf("s")).toBe("");
    expect(searchQueryOf("  s ")).toBe("");
    expect(searchQueryOf("")).toBe("");
  });

  test("two characters are, without the space around them", () => {
    expect(searchQueryOf(" so ")).toBe("so");
    expect(searchQueryOf("sodium")).toBe("sodium");
  });
});

describe("isReplaceable", () => {
  test("a pack file listed by hash cannot be replaced yet", () => {
    const listed: ContentRow = {
      ...item("mods/sodium.jar"),
      origin: { origin: "pack", fileId: null, projectId: null, source: null },
    };
    expect(isReplaceable(listed)).toBe(false);
  });

  test("a pack file with a CurseForge ID and a custom file can", () => {
    const shipped: ContentRow = {
      ...item("mods/create.jar"),
      origin: { origin: "pack", fileId: 11, projectId: 1011, source: null },
    };
    expect(isReplaceable(shipped)).toBe(true);
    expect(isReplaceable(item("mods/own.jar"))).toBe(true);
  });
});

describe("isManual", () => {
  test("a file without an address is the player's to download", () => {
    const blocked = siteFile("create.jar", "Create", null);
    expect(isManual(blocked)).toBe(true);
    expect(
      isManual({
        ...blocked,
        download: {
          servedBy: "curseforge",
          url: "https://edge.forgecdn.net/files/1/2/create.jar",
        },
      }),
    ).toBe(false);
  });
});
