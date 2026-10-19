import { beforeEach, describe, expect, test, vi } from "vitest";
import {
  createCustomInstance,
  customGameName,
  getLoaderVersions,
  loaderId,
} from "./custom";
import { invoke } from "./invoke";

vi.mock("./invoke", () => ({ invoke: vi.fn() }));

const invoked = vi.mocked(invoke);

beforeEach(() => {
  invoked.mockReset();
  invoked.mockResolvedValue(undefined);
});

describe("customGameName", () => {
  test("names plain Minecraft by its version", () => {
    expect(customGameName("1.21.1", null)).toBe("Minecraft 1.21.1");
  });

  test("names a loader after the game", () => {
    expect(
      customGameName("26.3", { kind: "neoforge", version: "26.3.0.94" }),
    ).toBe("Minecraft 26.3 with NeoForge 26.3.0.94");
    expect(
      customGameName("1.19.2", { kind: "fabric", version: "0.14.21" }),
    ).toBe("Minecraft 1.19.2 with Fabric 0.14.21");
  });
});

describe("loaderId", () => {
  test("is the name a pack manifest gives the loader", () => {
    expect(loaderId({ kind: "quilt", version: "0.29.2" })).toBe("quilt-0.29.2");
    expect(loaderId({ kind: "forge", version: "52.1.20" })).toBe(
      "forge-52.1.20",
    );
  });
});

describe("commands", () => {
  test("loader versions are asked for a loader on a Minecraft version", async () => {
    await getLoaderVersions("neoforge", "1.21.1");
    expect(invoked).toHaveBeenCalledWith("loader_versions", {
      loader: "neoforge",
      minecraftVersion: "1.21.1",
    });
  });

  test("a custom instance is created with the loader's manifest name or none", async () => {
    await createCustomInstance("Mine", "1.21.1", {
      kind: "neoforge",
      version: "21.1.264",
    });
    expect(invoked).toHaveBeenCalledWith("instance_create_custom", {
      name: "Mine",
      minecraftVersion: "1.21.1",
      loader: "neoforge-21.1.264",
    });
    await createCustomInstance("", "1.19.4", null);
    expect(invoked).toHaveBeenLastCalledWith("instance_create_custom", {
      name: "",
      minecraftVersion: "1.19.4",
      loader: null,
    });
  });
});
