import { describe, expect, test, vi } from "vitest";
import {
  addsAny,
  importSummary,
  nameInFolder,
  type ImportFile,
} from "./content-import";

vi.mock("./invoke", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));

const BASE = {
  path: "C:/Users/player/Downloads/sodium.jar",
  fileName: "sodium.jar",
  size: 1292934,
  title: "Sodium",
  version: "0.8.13",
  project: null,
};

const ADDED: ImportFile = {
  ...BASE,
  verdict: "add",
  folder: "mods",
  replaces: null,
};
const INSTALLED: ImportFile = {
  ...BASE,
  verdict: "installed",
  at: "mods/sodium.jar",
};
const MODPACK: ImportFile = { ...BASE, verdict: "modpack" };

describe("addsAny", () => {
  test("is true while one file is added", () => {
    expect(addsAny([INSTALLED, ADDED])).toBe(true);
  });

  test("is false when every file is left out", () => {
    expect(addsAny([INSTALLED, MODPACK])).toBe(false);
    expect(addsAny([])).toBe(false);
  });
});

describe("importSummary", () => {
  test("counts the added files against every picked one", () => {
    expect(importSummary([ADDED, INSTALLED, MODPACK])).toBe(
      "1 of 3 files will be imported",
    );
    expect(importSummary([ADDED])).toBe("1 of 1 file will be imported");
  });

  test("says nothing before a file is picked", () => {
    expect(importSummary(null)).toBe("");
    expect(importSummary([])).toBe("");
  });
});

describe("nameInFolder", () => {
  test("keeps the name of an instance path", () => {
    expect(nameInFolder("mods/old-beta.jar.disabled")).toBe(
      "old-beta.jar.disabled",
    );
    expect(nameInFolder("plain.jar")).toBe("plain.jar");
  });
});
