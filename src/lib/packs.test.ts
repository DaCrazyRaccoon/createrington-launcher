import { beforeEach, describe, expect, test, vi } from "vitest";
import type { Instance } from "./instances";
import { invoke } from "./invoke";
import {
  featuredOf,
  gameOf,
  getPackInstance,
  type FeaturedPack,
  type PackOffer,
} from "./packs";

vi.mock("./invoke", () => ({ invoke: vi.fn() }));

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

describe("getPackInstance", () => {
  const FEATURED: FeaturedPack = {
    slug: "createrington",
    name: "Createrington",
    summary: "Rails and sails",
    iconUrl: null,
    project: {
      name: "Createrington Rails 'n Sails",
      summary: "Rails and sails",
      iconUrl: "https://media.forgecdn.net/avatars/pack.png",
      url: "https://www.curseforge.com/minecraft/modpacks/createrington",
    },
    game: null,
    instance: null,
  };

  beforeEach(() => {
    vi.mocked(invoke)
      .mockReset()
      .mockResolvedValue(instance("a", "createrington"));
  });

  test("asks for the instance of a pack by its slug, with the name and the project it was shown with", async () => {
    await expect(getPackInstance(FEATURED)).resolves.toEqual(
      instance("a", "createrington"),
    );

    expect(invoke).toHaveBeenCalledWith("instance_of_pack", {
      slug: "createrington",
      name: "Createrington",
      project: FEATURED.project,
    });
  });

  test("sends no project for a pack whose release names none", async () => {
    await getPackInstance({ ...FEATURED, project: null });

    expect(invoke).toHaveBeenCalledWith("instance_of_pack", {
      slug: "createrington",
      name: "Createrington",
      project: null,
    });
  });
});
