import { describe, expect, test } from "vitest";
import {
  KIND_OF_FOLDER,
  kindLabel,
  kindsLabel,
  kindsOnSiteLabel,
  kindsSearchLabel,
  PACK_FOLDERS,
} from "./kinds";

describe("kindLabel", () => {
  test("names one item of a kind", () => {
    expect(kindLabel("mod")).toBe("Mod");
    expect(kindLabel("resourcepack")).toBe("Resource pack");
    expect(kindLabel("shader")).toBe("Shader");
    expect(kindLabel("modpack")).toBe("Modpack");
  });

  test("leaves a kind it does not know as it came", () => {
    expect(kindLabel("datapack")).toBe("datapack");
  });
});

describe("kindsLabel", () => {
  test("names a kind as a group", () => {
    expect(kindsLabel("mod")).toBe("Mods");
    expect(kindsLabel("resourcepack")).toBe("Resource packs");
    expect(kindsLabel("shader")).toBe("Shaders");
    expect(kindsLabel("modpack")).toBe("Modpacks");
  });

  test("leaves a kind it does not know as it came", () => {
    expect(kindsLabel("datapack")).toBe("datapack");
  });
});

describe("kindsOnSiteLabel", () => {
  test("says which kind a site is searched for", () => {
    expect(kindsOnSiteLabel("mod", "Modrinth", null)).toBe("Mods on Modrinth");
    expect(kindsOnSiteLabel("resourcepack", "CurseForge", null)).toBe(
      "Resource packs on CurseForge",
    );
    expect(kindsOnSiteLabel("shader", "Modrinth", null)).toBe(
      "Shaders on Modrinth",
    );
    expect(kindsOnSiteLabel("modpack", "CurseForge", null)).toBe(
      "Modpacks on CurseForge",
    );
  });

  test("names the game it is searched for when there is one", () => {
    expect(
      kindsOnSiteLabel("mod", "CurseForge", "Minecraft 1.21.1 and NeoForge"),
    ).toBe("Mods on CurseForge for Minecraft 1.21.1 and NeoForge");
    expect(kindsOnSiteLabel("shader", "Modrinth", "Minecraft 1.21.1")).toBe(
      "Shaders on Modrinth for Minecraft 1.21.1",
    );
  });

  test("leaves a kind it does not know as it came", () => {
    expect(kindsOnSiteLabel("datapack", "Modrinth", null)).toBe(
      "datapack on Modrinth",
    );
    expect(kindsOnSiteLabel("datapack", "Modrinth", "Minecraft 1.21.1")).toBe(
      "datapack on Modrinth for Minecraft 1.21.1",
    );
  });
});

describe("kindsSearchLabel", () => {
  test("names the search of a kind", () => {
    expect(kindsSearchLabel("mod")).toBe("Search mods");
    expect(kindsSearchLabel("resourcepack")).toBe("Search resource packs");
    expect(kindsSearchLabel("shader")).toBe("Search shaders");
    expect(kindsSearchLabel("modpack")).toBe("Search modpacks");
  });

  test("leaves a kind it does not know as it came", () => {
    expect(kindsSearchLabel("datapack")).toBe("Search datapack");
  });
});

describe("PACK_FOLDERS", () => {
  test("lists the folders in the order the tabs show them, each with a kind", () => {
    expect(PACK_FOLDERS).toEqual(["mods", "resourcepacks", "shaderpacks"]);
    expect(PACK_FOLDERS.map((folder) => KIND_OF_FOLDER[folder])).toEqual([
      "mod",
      "resourcepack",
      "shader",
    ]);
  });
});
