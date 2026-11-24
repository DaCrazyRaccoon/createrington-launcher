import { describe, expect, test } from "vitest";
import { KIND_OF_FOLDER, kindLabel, kindsLabel, PACK_FOLDERS } from "./kinds";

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
