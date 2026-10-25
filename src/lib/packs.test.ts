import { beforeEach, describe, expect, test, vi } from "vitest";
import type { Instance } from "./instances";
import { invoke } from "./invoke";
import {
  featuredOf,
  forgetPacks,
  gameOf,
  listPacks,
  type PackOffer,
} from "./packs";

vi.mock("./invoke", () => ({ invoke: vi.fn() }));

const MINUTE_MS = 60 * 1000;

function instance(id: string, slug: string): Instance {
  return {
    id,
    name: id,
    origin: { source: "createrington", slug },
    createdAt: 0,
    project: null,
  };
}

function offer(slug: string, loader: string | null): PackOffer {
  return {
    slug,
    source: "curseforge",
    name: slug,
    summary: null,
    iconUrl: null,
    server: null,
    latest: loader
      ? {
          project: null,
          version: "1.0.0",
          minecraftVersion: "1.21.1",
          modLoader: { id: loader },
          javaMajorVersion: 21,
          zip: {
            fileId: 1,
            fileName: "pack.zip",
            url: "https://example.com/pack.zip",
            size: 1,
            sha1: "0".repeat(40),
            servedBy: "curseforge",
          },
        }
      : null,
  };
}

describe("listPacks", () => {
  beforeEach(() => {
    forgetPacks();
    vi.mocked(invoke).mockReset();
  });

  test("asks the app once and answers from what it said for ten minutes", async () => {
    vi.mocked(invoke).mockResolvedValue([offer("test-server", null)]);

    await listPacks(0);
    const again = await listPacks(9 * MINUTE_MS);

    expect(again.map((pack) => pack.slug)).toEqual(["test-server"]);
    expect(invoke).toHaveBeenCalledTimes(1);
    expect(invoke).toHaveBeenCalledWith("packs_list");

    await listPacks(10 * MINUTE_MS);
    expect(invoke).toHaveBeenCalledTimes(2);
  });

  test("asks once for calls that come while it is asking", async () => {
    vi.mocked(invoke).mockResolvedValue([]);

    await Promise.all([listPacks(0), listPacks(0)]);

    expect(invoke).toHaveBeenCalledTimes(1);
  });

  test("keeps nothing of an answer that arrives after the player signed out", async () => {
    let answer: (offers: PackOffer[]) => void = () => undefined;
    vi.mocked(invoke).mockReturnValueOnce(
      new Promise((resolve) => {
        answer = resolve;
      }),
    );
    vi.mocked(invoke).mockResolvedValueOnce([offer("createrington", null)]);

    const before = listPacks(0);
    forgetPacks();
    answer([offer("test-server", null)]);
    await before;
    const after = await listPacks(1);

    expect(after.map((pack) => pack.slug)).toEqual(["createrington"]);
    expect(invoke).toHaveBeenCalledTimes(2);
  });

  test("asks again after a failure", async () => {
    vi.mocked(invoke).mockRejectedValueOnce({ kind: "network", message: "" });
    vi.mocked(invoke).mockResolvedValueOnce([]);

    await expect(listPacks(0)).rejects.toMatchObject({ kind: "network" });
    await expect(listPacks(1)).resolves.toEqual([]);
    expect(invoke).toHaveBeenCalledTimes(2);
  });
});

describe("gameOf", () => {
  test("names the loader this launcher installs and the Minecraft version", () => {
    expect(gameOf(offer("a", "neoforge-21.1.249").latest)).toEqual({
      minecraftVersion: "1.21.1",
      loader: "neoforge",
      loaderVersion: "21.1.249",
    });
  });

  test("knows Fabric, Forge and Quilt too", () => {
    expect(gameOf(offer("a", "fabric-0.16.5").latest)).toEqual({
      minecraftVersion: "1.21.1",
      loader: "fabric",
      loaderVersion: "0.16.5",
    });
    expect(gameOf(offer("a", "forge-52.1.0").latest)).toEqual({
      minecraftVersion: "1.21.1",
      loader: "forge",
      loaderVersion: "52.1.0",
    });
    expect(gameOf(offer("a", "quilt-0.29.2").latest)).toEqual({
      minecraftVersion: "1.21.1",
      loader: "quilt",
      loaderVersion: "0.29.2",
    });
  });

  test("keeps the version of a loader it does not know", () => {
    expect(gameOf(offer("a", "liteloader-1.12.2").latest)).toEqual({
      minecraftVersion: "1.21.1",
      loader: null,
      loaderVersion: null,
    });
  });

  test("has nothing to say about a pack without a release", () => {
    expect(gameOf(null)).toBeNull();
  });
});

describe("featuredOf", () => {
  test("pairs every offered pack with the first instance of its slug", () => {
    const first = instance("one", "createrington");
    const copy = instance("two", "createrington");

    const featured = featuredOf(
      [offer("createrington", "neoforge-21.1.249"), offer("test-server", null)],
      [first, copy],
    );

    expect(
      featured.map((pack) => [pack.slug, pack.instance?.id ?? null]),
    ).toEqual([
      ["createrington", "one"],
      ["test-server", null],
    ]);
  });

  test("offers a pack whose instance was removed as not installed again", () => {
    const featured = featuredOf([offer("test-server", null)], []);

    expect(featured[0].instance).toBeNull();
  });
});
