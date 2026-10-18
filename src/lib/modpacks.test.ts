import { describe, expect, test, vi } from "vitest";
import type { ContentFile } from "./contents";
import {
  isPackFile,
  newestFitting,
  packFits,
  packGameLine,
  packVersionLine,
  versionsOfPacks,
  type PackVersion,
  type PackVersions,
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
    pageUrl: "https://modrinth.com/modpack/fabulously-optimized",
    download: { url: null },
    displayName: id,
    releaseType: "release",
    publishedAt: null,
    gameVersions,
    loaders,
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

describe("newestFitting", () => {
  test("is the first version this launcher installs", () => {
    const versions: PackVersions = {
      files: [
        version("quilt", false, ["quilt"]),
        version("beta", true),
        version("old", true),
      ],
      pagination: PAGINATION,
      held: null,
    };
    expect(newestFitting(versions)?.id).toBe("beta");
  });

  test("is nothing when no version fits", () => {
    const versions: PackVersions = {
      files: [version("quilt", false, ["quilt"])],
      pagination: PAGINATION,
      held: null,
    };
    expect(newestFitting(versions)).toBeNull();
  });
});

describe("versionsOfPacks", () => {
  test("keeps the fit of every version and names the held one as installed", () => {
    const converted = versionsOfPacks({
      files: [version("new", true), version("quilt", false, ["quilt"])],
      pagination: PAGINATION,
      held: "new",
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
    expect(packGameLine({ minecraftVersion: "26.2", loader: "fabric" })).toBe(
      "Fabric 26.2",
    );
    expect(packGameLine({ minecraftVersion: "1.19.4", loader: null })).toBe(
      "Minecraft 1.19.4",
    );
  });
});

describe("isPackFile", () => {
  test("goes by the extension, whatever its case", () => {
    expect(isPackFile("C:\\packs\\Fabulously.Optimized-v14.1.1.mrpack")).toBe(
      true,
    );
    expect(isPackFile("/home/matej/pack.MRPACK")).toBe(true);
    expect(isPackFile("pack.zip")).toBe(false);
    expect(isPackFile("notes.txt")).toBe(false);
  });
});
