import { describe, expect, test, vi } from "vitest";
import { contentKey, pathKey, twinKeys, type ContentItem } from "./contents";

vi.mock("./invoke", () => ({ invoke: vi.fn() }));

function item(path: string): ContentItem {
  const enabled = !path.endsWith(".disabled");
  const [folder, file] = path.split("/");
  return {
    folder: folder as ContentItem["folder"],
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
