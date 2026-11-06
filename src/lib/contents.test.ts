import { describe, expect, test, vi } from "vitest";
import {
  activeFilters,
  admits,
  categoryGroups,
  contentKey,
  detailProjectOf,
  fileVersion,
  filtersFor,
  isReplaceable,
  newestOf,
  NO_NARROWING,
  pathKey,
  replacedFileOf,
  searchQueryOf,
  siteOf,
  twinKeys,
  type ContentFile,
  type ContentOrigin,
  type ContentRow,
} from "./contents";

vi.mock("./invoke", () => ({ invoke: vi.fn() }));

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

  test("sends the loader and the Minecraft version for modpacks only", () => {
    const packs = filtersFor(narrowing, null, "modrinth", "modpack");
    expect(packs.loader).toBe("fabric");
    expect(packs.minecraftVersion).toBe("1.21.1");
    expect(packs.environment).toBeNull();
    expect(activeFilters(packs)).toBe(3);

    const mods = filtersFor(narrowing, "newest", "modrinth", "mod");
    expect(mods.loader).toBeNull();
    expect(mods.minecraftVersion).toBeNull();
    expect(mods.environment).toBe("client");
    expect(activeFilters(mods)).toBe(2);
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

describe("newestOf", () => {
  const typed = (id: string, releaseType: string): ContentFile => ({
    ...siteFile(`${id}.jar`, id, null),
    id,
    releaseType,
  });
  const always = () => true;
  const files = [
    typed("beta-2", "beta"),
    typed("release-1", "release"),
    typed("beta-1", "beta"),
  ];

  test("the newest file the level admits, ahead of the installed one", () => {
    expect(newestOf(files, "beta-1", always, "release")?.id).toBe("release-1");
    expect(newestOf(files, "beta-1", always, "beta")?.id).toBe("beta-2");
    expect(newestOf(files, null, always, "release")?.id).toBe("release-1");
  });

  test("an installed file above the level is the newest, never an older one", () => {
    expect(newestOf(files, "beta-2", always, "release")?.id).toBe("beta-2");
  });

  test("a project without a file at the level still installs its newest fitting one", () => {
    const betas = [typed("beta-2", "beta"), typed("beta-1", "beta")];
    expect(newestOf(betas, null, always, "release")?.id).toBe("beta-2");
    expect(
      newestOf(betas, null, (file) => file.id === "beta-1", "release")?.id,
    ).toBe("beta-1");
    expect(newestOf(betas, null, () => false, "release")).toBeNull();
  });
});

describe("admits", () => {
  test("a level admits the files finished enough for it", () => {
    expect(admits("release", "release")).toBe(true);
    expect(admits("release", "beta")).toBe(false);
    expect(admits("beta", "beta")).toBe(true);
    expect(admits("beta", "alpha")).toBe(false);
    expect(admits("alpha", "alpha")).toBe(true);
  });

  test("a mark neither site names counts only when everything does", () => {
    expect(admits("beta", "nightly")).toBe(false);
    expect(admits("alpha", "nightly")).toBe(true);
  });
});
