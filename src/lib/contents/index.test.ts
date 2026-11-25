import { describe, expect, test, vi } from "vitest";
import {
  activeFilters,
  categoryGroups,
  contentKey,
  detailProjectOf,
  fileVersion,
  filtersFor,
  isCustom,
  isManual,
  isReplaceable,
  NO_NARROWING,
  pathKey,
  projectDownloadOf,
  projectKey,
  releaseTypeLabel,
  releaseTypeTone,
  replacedFileOf,
  resultCount,
  searchQueryOf,
  siteOf,
  targetLabel,
  twinKeys,
  updateDownloadOf,
  updateLabel,
  versionOf,
  type ContentFile,
  type ContentOrigin,
  type ContentRow,
  type ContentUpdateRow,
  type Project,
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

function fromModrinth(path: string): ContentRow {
  return {
    ...item(path),
    origin: {
      origin: "added",
      addedAt: 0,
      source: "modrinth",
      projectId: "AANobbMI",
      versionId: "mc1.21.1-0.6.0",
    },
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

describe("isCustom", () => {
  test("is false for a file the pack ships and true for what the player added", () => {
    const shipped: ContentRow = {
      ...item("mods/create.jar"),
      origin: { origin: "pack", fileId: 11, projectId: 1011, source: null },
    };
    expect(isCustom(shipped)).toBe(false);
    expect(isCustom(fromModrinth("mods/sodium.jar"))).toBe(true);
    expect(isCustom(item("mods/own.jar"))).toBe(true);
  });
});

describe("projectKey", () => {
  test("tells the same ID on two sites apart", () => {
    expect(projectKey({ source: "curseforge", id: "238222" })).toBe(
      "curseforge:238222",
    );
    expect(projectKey({ source: "modrinth", id: "238222" })).not.toBe(
      projectKey({ source: "curseforge", id: "238222" }),
    );
  });
});

describe("versionOf", () => {
  test("is the version the site gave when there is one", () => {
    const row = { ...fromModrinth("mods/sodium-0.6.9.jar"), version: "0.6.13" };
    expect(versionOf(row)).toBe("0.6.13");
  });

  test("is read from the file name of a site's file without one", () => {
    const create = {
      ...fromModrinth("mods/create-1.21.1-6.0.6.jar"),
      title: "Create",
    };
    expect(versionOf(create)).toBe("1.21.1-6.0.6");

    const sodium = {
      ...fromModrinth("mods/sodium-neoforge-0.6.13+mc1.21.1.jar"),
      title: "Sodium",
    };
    expect(versionOf(sodium)).toBe("0.6.13+mc1.21.1");
  });

  test("is nothing when the file name holds no version", () => {
    const row = { ...fromModrinth("mods/sodium.jar"), title: "Sodium" };
    expect(versionOf(row)).toBeNull();
  });

  test("is not guessed for a file no site knows", () => {
    expect(versionOf(item("mods/create-1.21.1-6.0.6.jar"))).toBeNull();
    expect(
      versionOf({ ...item("mods/create-1.21.1-6.0.6.jar"), version: "6.0.6" }),
    ).toBe("6.0.6");
  });
});

describe("updateLabel", () => {
  const update = (
    fileName: string,
    version: string | null = null,
  ): ContentUpdateRow => ({
    source: "modrinth",
    path: "mods/sodium.jar",
    projectId: "AANobbMI",
    installedId: "old",
    fileId: "new",
    fileName,
    version,
  });

  test("is the version the site gave when there is one", () => {
    expect(updateLabel(update("sodium-0.6.13.jar", "0.6.13"), "any.jar")).toBe(
      "0.6.13",
    );
  });

  test("is the part of the file name that differs from the installed one, cut at separators", () => {
    expect(updateLabel(update("sodium-0.6.13.jar"), "sodium-0.6.9.jar")).toBe(
      "0.6.13",
    );
    expect(
      updateLabel(
        update("sodium-0.6.13+mc1.21.1.jar"),
        "sodium-0.6.9+mc1.21.1.jar",
      ),
    ).toBe("0.6.13");
    expect(updateLabel(update("mod-1.3.10.jar"), "mod-1.2.10.jar")).toBe(
      "1.3.10",
    );
  });

  test("is the whole name when nothing is shared or nothing differs", () => {
    expect(updateLabel(update("renamed-2.jar"), "sodium-1.jar")).toBe(
      "renamed-2",
    );
    expect(updateLabel(update("sodium.jar"), "sodium.jar")).toBe("sodium");
  });
});

describe("releaseTypeTone and releaseTypeLabel", () => {
  test("each release type the launcher knows has its tone and its label", () => {
    expect(releaseTypeTone("release")).toBe("success");
    expect(releaseTypeTone("beta")).toBe("primary");
    expect(releaseTypeTone("alpha")).toBe("destructive");
    expect(releaseTypeLabel("release")).toBe("Release");
    expect(releaseTypeLabel("beta")).toBe("Beta");
    expect(releaseTypeLabel("alpha")).toBe("Alpha");
  });

  test("a type the launcher does not know is neutral and named as it came, capitalised", () => {
    expect(releaseTypeTone("snapshot")).toBe("neutral");
    expect(releaseTypeLabel("snapshot")).toBe("Snapshot");
  });
});

describe("targetLabel", () => {
  test("names the game and the loader an instance runs", () => {
    expect(
      targetLabel({ minecraftVersion: "1.21.1", loader: "neoforge" }),
    ).toBe("Minecraft 1.21.1 and NeoForge");
  });

  test("names only what is known", () => {
    expect(targetLabel({ minecraftVersion: "1.21.1", loader: null })).toBe(
      "Minecraft 1.21.1",
    );
    expect(targetLabel({ minecraftVersion: null, loader: "fabric" })).toBe(
      "Fabric",
    );
    expect(targetLabel({ minecraftVersion: null, loader: null })).toBe("");
  });

  test("keeps the name of a loader the launcher does not know", () => {
    expect(targetLabel({ minecraftVersion: null, loader: "rift" })).toBe(
      "rift",
    );
  });
});

describe("updateDownloadOf", () => {
  test("describes the update of a site's file by its title, kind and icon", () => {
    const row: ContentRow = {
      ...fromModrinth("resourcepacks/fresh.zip"),
      title: "Fresh Animations",
      iconUrl: null,
      logoUrl: "https://cdn.modrinth.com/fresh.png",
    };
    expect(updateDownloadOf(row, "fresh-1.10.zip")).toEqual({
      kind: "resourcepack",
      action: "update",
      name: "Fresh Animations",
      file: "fresh-1.10.zip",
      iconUrl: "https://cdn.modrinth.com/fresh.png",
    });
  });

  test("prefers the icon over the logo and names a file no site knows by its file name", () => {
    const row: ContentRow = {
      ...item("shaderpacks/own.zip"),
      title: "Own",
      iconUrl: "launcher://icon/own.png",
      logoUrl: "https://example.com/own.png",
    };
    expect(updateDownloadOf(row, "own-2.zip")).toMatchObject({
      kind: "shader",
      name: "own.zip",
      iconUrl: "launcher://icon/own.png",
    });
  });
});

describe("projectDownloadOf", () => {
  const project = (kind: string): Project => ({
    source: "modrinth",
    id: "AANobbMI",
    slug: "sodium",
    kind,
    name: "Sodium",
    summary: null,
    author: null,
    iconUrl: "https://cdn.modrinth.com/sodium.png",
    url: "https://modrinth.com/mod/sodium",
  });

  test("describes the download of a project's file with what is done to it", () => {
    const file = siteFile("sodium-0.6.13.jar", "Sodium 0.6.13", "0.6.13");
    expect(projectDownloadOf(project("mod"), file, "install")).toEqual({
      kind: "mod",
      action: "install",
      name: "Sodium",
      file: "sodium-0.6.13.jar",
      iconUrl: "https://cdn.modrinth.com/sodium.png",
    });
    expect(projectDownloadOf(project("mod"), file, "update").action).toBe(
      "update",
    );
  });

  test("files a kind the Downloads list does not know under other", () => {
    const file = siteFile("data.zip", "Data", null);
    expect(projectDownloadOf(project("datapack"), file, "install").kind).toBe(
      "other",
    );
  });
});
