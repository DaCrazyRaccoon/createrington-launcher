import { describe, expect, it } from "vitest";
import {
  becomesLine,
  copiedBytes,
  existingLine,
  foundMatches,
  gameOfFound,
  holdingAmount,
  holdingLine,
  isPresent,
  packLine,
  lastPlayedLabel,
  summaryLine,
  tickedAtFirst,
  worldsLine,
  type FoundInstance,
  type ImportHolding,
  type ImportKind,
} from "./importing";

const RAILS: FoundInstance = {
  launcher: "curseforge",
  name: "Createrington Rails 'n Sails",
  folder: "C:/curseforge/minecraft/Instances/Createrington Rails 'n Sails",
  minecraftVersion: "1.21.1",
  loader: "neoforge-21.1.249",
  pack: {
    site: "curseforge",
    projectId: "1660984",
    versionId: "9298117",
    name: "Createrington Rails 'n Sails",
    version: "1.5.2",
  },
  existing: [],
  installs: true,
  lastPlayed: 1_792_764_922,
  worlds: 4,
  memoryMb: null,
  iconUrl: null,
};

const UNLINKED: FoundInstance = {
  ...RAILS,
  launcher: "modrinth",
  name: "Createrington Cogs & Steam",
  loader: "neoforge-21.1.222",
  pack: null,
  installs: false,
  memoryMb: 8192,
};

function holding(
  kind: ImportKind,
  entries: string[],
  extra: Partial<ImportHolding> = {},
): ImportHolding {
  return {
    kind,
    entries,
    count: entries.length,
    memoryMb: null,
    second: 0,
    off: 0,
    names: entries,
    ...extra,
  };
}

describe("found instances", () => {
  it("are told by their modpack and game", () => {
    expect(packLine(RAILS)).toBe("Createrington Rails 'n Sails 1.5.2");
    expect(packLine(UNLINKED)).toBe("No linked modpack");
    expect(
      packLine({
        ...RAILS,
        pack: { ...RAILS.pack!, site: "modrinth", name: null, version: null },
      }),
    ).toBe("Modrinth modpack");
    expect(gameOfFound(RAILS)).toEqual({
      minecraftVersion: "1.21.1",
      loader: "neoforge",
      loaderVersion: "21.1.249",
    });
    expect(gameOfFound({ ...RAILS, loader: "liteloader" })).toEqual({
      minecraftVersion: "1.21.1",
      loader: "liteloader",
      loaderVersion: null,
    });
    expect(gameOfFound({ ...RAILS, loader: null })).toEqual({
      minecraftVersion: "1.21.1",
      loader: null,
      loaderVersion: null,
    });
  });

  it("say what they become", () => {
    expect(becomesLine(RAILS)).toBe(
      "Installs Createrington Rails 'n Sails 1.5.2 from CurseForge as a new instance and copies what you select. Nothing changes in the CurseForge app.",
    );
    expect(becomesLine(UNLINKED)).toBe(
      "Creates a custom instance with NeoForge 21.1.222 for Minecraft 1.21.1 and copies what you select. Nothing changes in the Modrinth App.",
    );
  });

  it("ask about the instance, or the instances, the launcher has of the modpack", () => {
    const one = { id: "a", name: "Rails 'n Sails", folder: "Rails 'n Sails" };
    const two = { ...one, id: "b", folder: "Rails 'n Sails (2)" };
    expect(existingLine({ ...RAILS, existing: [one] })).toBe(
      "Rails 'n Sails is already in your library. Import a new copy or replace it?",
    );
    expect(existingLine({ ...RAILS, existing: [one, two] })).toBe(
      "2 instances of this modpack are already in your library. Import a new copy or replace one?",
    );
  });

  it("are searched by name and modpack", () => {
    expect(foundMatches(RAILS, "rails")).toBe(true);
    expect(foundMatches(RAILS, " 1.5.2 ")).toBe(true);
    expect(foundMatches(RAILS, "cogs")).toBe(false);
    expect(foundMatches(RAILS, "")).toBe(true);
  });

  it("show the day they were last played", () => {
    const now = new Date(2026, 9, 25, 12);
    const at = (date: Date) => Math.floor(date.getTime() / 1000);
    expect(lastPlayedLabel(null, now)).toBe("Not played yet");
    expect(lastPlayedLabel(at(new Date(2026, 9, 25, 1)), now)).toBe("Today");
    expect(lastPlayedLabel(at(new Date(2026, 9, 24, 23)), now)).toBe(
      "Yesterday",
    );
    expect(lastPlayedLabel(at(new Date(2026, 9, 3)), now)).toBe(
      new Date(2026, 9, 3).toLocaleDateString(undefined, {
        day: "numeric",
        month: "short",
      }),
    );
  });
});

describe("holdings", () => {
  it("are described as the tick step shows them", () => {
    const worlds = holding("worlds", ["saves"], {
      count: 6,
      names: ["New World", "test", "world", "Another"],
    });
    expect(holdingLine(worlds)).toBe(
      "New World, test, world, Another and 2 more",
    );
    const packs = holding("packs", ["resourcepacks", "shaderpacks"], {
      count: 3,
      second: 1,
    });
    expect(holdingLine(packs)).toBe("3 resource packs, 1 shader");
    expect(holdingLine(holding("servers", []))).toBe("None");
    expect(holdingLine(holding("mods", []))).toBe("None");
    const memory = holding("memory", [], { memoryMb: 8192 });
    expect(holdingLine(memory)).toBe("8 GB");
    expect(holdingLine(holding("memory", [], { memoryMb: 6000 }))).toBe(
      "5.9 GB",
    );
    expect(holdingLine(holding("memory", [], { memoryMb: 2560 }))).toBe(
      "2.5 GB",
    );
    expect(holdingLine(holding("memory", []))).toBe("Not set");
    const mods = holding("mods", ["mods"], { count: 219, off: 1 });
    expect(holdingLine(mods)).toBe("Added by you, 1 disabled");
    expect(holdingAmount(mods, null)).toBe("219 mods");
    expect(holdingLine(holding("mods", ["mods"], { count: null }))).toBe(
      "Not in the modpack",
    );
  });

  it("show their size once it is measured", () => {
    const worlds = holding("worlds", ["saves"], { count: 4 });
    expect(holdingAmount(worlds, null)).toBeNull();
    expect(
      holdingAmount(worlds, [{ kind: "worlds", bytes: 4_900_000_000 }]),
    ).toBe("4.9 GB");
    expect(holdingAmount(holding("servers", []), null)).toBe("");
    expect(
      holdingAmount(holding("options", ["options.txt"]), [
        { kind: "options", bytes: 0 },
      ]),
    ).toBe("");
  });

  it("are ticked when present, except other files", () => {
    const ticked = tickedAtFirst([
      holding("worlds", ["saves"]),
      holding("servers", []),
      holding("memory", [], { memoryMb: 8192 }),
      holding("other", ["emi.json"]),
    ]);
    expect([...ticked]).toEqual(["worlds", "memory"]);
  });

  it("leave added mods unticked when only the install can tell which they are", () => {
    expect([
      ...tickedAtFirst([holding("mods", ["mods"], { count: null })]),
    ]).toEqual([]);
    expect([
      ...tickedAtFirst([holding("mods", ["mods/sodium.jar"], { count: 1 })]),
    ]).toEqual(["mods"]);
  });

  it("add up what is ticked", () => {
    const sizes = [
      { kind: "worlds" as const, bytes: 4_900_000_000 },
      { kind: "screenshots" as const, bytes: 227_000_000 },
    ];
    expect(copiedBytes(sizes, new Set<ImportKind>(["worlds"]))).toBe(
      4_900_000_000,
    );
    expect(copiedBytes(null, new Set<ImportKind>(["worlds"]))).toBeNull();
    expect(summaryLine(5_127_000_000, 2, false)).toBe(
      "Installs the modpack and copies 5.1 GB",
    );
    expect(summaryLine(null, 2, true)).toBe("Copies what you select");
    expect(summaryLine(0, 0, true)).toBe("Nothing to copy");
  });
});

describe("isPresent", () => {
  it("is true for a holding with entries and for a memory setting", () => {
    expect(isPresent(holding("worlds", ["New World"]))).toBe(true);
    expect(isPresent(holding("memory", [], { memoryMb: 8192 }))).toBe(true);
  });

  it("is false for a holding with neither, whatever it counts", () => {
    expect(isPresent(holding("worlds", []))).toBe(false);
    expect(isPresent(holding("mods", [], { count: 3 }))).toBe(false);
    expect(isPresent(holding("memory", []))).toBe(false);
  });
});

describe("worldsLine", () => {
  it("counts the worlds of a found instance", () => {
    expect(worldsLine(0)).toBe("No worlds");
    expect(worldsLine(1)).toBe("1 world");
    expect(worldsLine(4)).toBe("4 worlds");
  });
});
