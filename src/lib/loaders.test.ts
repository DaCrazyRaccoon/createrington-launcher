import { describe, expect, test } from "vitest";
import {
  gameDetails,
  gameLine,
  LOADER_KINDS,
  loaderLine,
  loaderName,
  loaderNamed,
  loaderPartsOf,
} from "./loaders";

describe("LOADER_KINDS", () => {
  test("lists the loaders in the order a picker shows them", () => {
    expect(LOADER_KINDS).toEqual(["neoforge", "forge", "fabric", "quilt"]);
  });
});

describe("loaderNamed", () => {
  test("finds a loader the launcher installs, whatever its case", () => {
    expect(loaderNamed("neoforge")).toBe("neoforge");
    expect(loaderNamed("NeoForge")).toBe("neoforge");
    expect(loaderNamed("QUILT")).toBe("quilt");
  });

  test("knows no other loader", () => {
    expect(loaderNamed("liteloader")).toBeNull();
    expect(loaderNamed("")).toBeNull();
    expect(loaderNamed("toString")).toBeNull();
  });
});

describe("loaderName", () => {
  test("writes a known loader as its makers do", () => {
    expect(loaderName("neoforge")).toBe("NeoForge");
    expect(loaderName("forge")).toBe("Forge");
    expect(loaderName("fabric")).toBe("Fabric");
    expect(loaderName("quilt")).toBe("Quilt");
    expect(loaderName("Neoforge")).toBe("NeoForge");
  });

  test("leaves a loader it does not know as it came", () => {
    expect(loaderName("liteloader")).toBe("liteloader");
  });
});

describe("loaderPartsOf", () => {
  test("takes the id of a pack manifest apart at its first hyphen", () => {
    expect(loaderPartsOf("neoforge-21.1.249")).toEqual({
      name: "neoforge",
      version: "21.1.249",
    });
    expect(loaderPartsOf("forge-47.4.0-beta")).toEqual({
      name: "forge",
      version: "47.4.0-beta",
    });
  });

  test("has no version for a bare name", () => {
    expect(loaderPartsOf("fabric")).toEqual({ name: "fabric", version: null });
  });
});

describe("loaderLine", () => {
  test("names the loader with its version", () => {
    expect(loaderLine("neoforge", "21.1.249")).toBe("NeoForge 21.1.249");
    expect(loaderLine("liteloader", "1.12.2")).toBe("liteloader 1.12.2");
  });

  test("names the loader alone without one", () => {
    expect(loaderLine("forge", null)).toBe("Forge");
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

  test("names Minecraft when there is no loader", () => {
    expect(
      gameLine({
        minecraftVersion: "1.21.1",
        loader: null,
        loaderVersion: null,
      }),
    ).toBe("Minecraft 1.21.1");
  });

  test("keeps the name of a loader the launcher does not know", () => {
    expect(
      gameLine({
        minecraftVersion: "1.12.2",
        loader: "liteloader",
        loaderVersion: null,
      }),
    ).toBe("liteloader 1.12.2");
  });

  test("is empty while nothing is known", () => {
    expect(gameLine(null)).toBeNull();
  });
});

describe("gameDetails", () => {
  test("names the loader with its version and the Minecraft version", () => {
    expect(
      gameDetails({
        minecraftVersion: "1.21.1",
        loader: "neoforge",
        loaderVersion: "21.1.249",
      }),
    ).toBe("NeoForge 21.1.249 · Minecraft 1.21.1");
  });

  test("plain Minecraft has no loader", () => {
    expect(
      gameDetails({
        minecraftVersion: "1.21.1",
        loader: null,
        loaderVersion: null,
      }),
    ).toBe("Minecraft 1.21.1");
  });

  test("a loader without a known version is named alone", () => {
    expect(
      gameDetails({
        minecraftVersion: "1.20.1",
        loader: "forge",
        loaderVersion: null,
      }),
    ).toBe("Forge · Minecraft 1.20.1");
  });

  test("nothing is known before the pack is", () => {
    expect(gameDetails(null)).toBeNull();
  });
});
