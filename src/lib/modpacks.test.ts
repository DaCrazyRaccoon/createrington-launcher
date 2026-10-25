import { describe, expect, test, vi } from "vitest";
import type { ContentFile } from "./contents";
import {
  isPackFile,
  packFits,
  packGameLine,
  packVersionLine,
  versionsOfPacks,
  type PackVersion,
} from "./modpacks";

vi.mock("./invoke", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));

function file(
  id: string,
  loaders: string[],
  gameVersions: string[],
): ContentFile {
  return {
    source: "modrinth",
    projectId: "1KVo5zza",
    id,
    fileName: `fo-${id}.mrpack`,
    size: 1,
    sha1: "0".repeat(40),
    pageUrl: "https://modrinth.com/modpack/fabulously-optimized",
    download: { servedBy: "manual", url: null },
    displayName: id,
    version: null,
    releaseType: "release",
    publishedAt: null,
    gameVersions,
    loaders,
    dependencies: [],
    downloads: null,
    changelog: null,
  };
}

function version(
  id: string,
  fits: boolean,
  loaders = ["fabric"],
  gameVersions = ["1.21.1"],
): PackVersion {
  return { ...file(id, loaders, gameVersions), fits };
}

const PAGINATION = { page: 0, limit: 20, total: 3, totalPages: 1 };

describe("versionsOfPacks", () => {
  test("keeps the fit of every version and names the held one as installed", () => {
    const converted = versionsOfPacks({
      files: [version("new", true), version("quilt", false, ["quilt"])],
      pagination: PAGINATION,
      held: "new",
      newest: null,
    });
    expect(converted.installed).toBe("new");
    expect(converted.target).toEqual({ minecraftVersion: null, loader: null });
    expect(converted.files.map(packFits)).toEqual([true, false]);
  });

  test("a plain content file counts as fitting", () => {
    expect(packFits(file("x", ["fabric"], ["1.21.1"]))).toBe(true);
  });
});

describe("packVersionLine", () => {
  test("names the loaders and the Minecraft versions", () => {
    expect(packVersionLine(file("x", ["fabric"], ["26.3"]))).toBe(
      "Fabric 26.3",
    );
    expect(
      packVersionLine(file("x", ["neoforge", "forge"], ["1.21.1", "1.21"])),
    ).toBe("NeoForge Forge 1.21.1 1.21");
    expect(packVersionLine(file("x", ["liteloader"], []))).toBe("liteloader");
  });

  test("falls back to the file name when the version names nothing", () => {
    expect(packVersionLine(file("x", [], []))).toBe("fo-x.mrpack");
  });
});

describe("packGameLine", () => {
  test("names the loader or plain Minecraft", () => {
    expect(
      packGameLine({
        minecraftVersion: "26.2",
        loader: "fabric",
        loaderVersion: "0.16.5",
      }),
    ).toBe("Fabric 26.2");
    expect(
      packGameLine({
        minecraftVersion: "1.19.4",
        loader: null,
        loaderVersion: null,
      }),
    ).toBe("Minecraft 1.19.4");
  });
});

describe("isPackFile", () => {
  test("goes by the extension, whatever its case", () => {
    expect(isPackFile("C:\\packs\\Fabulously.Optimized-v14.1.1.mrpack")).toBe(
      true,
    );
    expect(isPackFile("/home/matej/pack.MRPACK")).toBe(true);
    expect(isPackFile("Createrington-1.3.3.zip")).toBe(true);
    expect(isPackFile("notes.txt")).toBe(false);
    expect(isPackFile("archive.7z")).toBe(false);
  });
});
