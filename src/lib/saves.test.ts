import { describe, expect, it } from "vitest";
import {
  backedUpLine,
  backupMatches,
  isNewerVersion,
  isValidWorldName,
  newestBackupOf,
  playedLine,
  sizeLabel,
  worldMatches,
  type Backup,
  type WorldRow,
} from "./saves";

const WORLD: WorldRow = {
  folder: "New World",
  name: "Rails 'n Sails base",
  lastPlayedMs: null,
  mode: "survival",
  hardcore: false,
  cheats: false,
  version: "1.21.1",
  playedSeconds: null,
  seed: null,
  iconAt: null,
  iconUrl: null,
  inGame: false,
  damaged: false,
};

const BACKUP: Backup = {
  file: "2026-10-22_18-04-11_New World.zip",
  folder: "New World",
  name: "Rails 'n Sails base",
  madeAt: 0,
  bytes: 0,
  automatic: false,
};

describe("isNewerVersion", () => {
  it("compares release versions part by part", () => {
    expect(isNewerVersion("1.21.4", "1.21.1")).toBe(true);
    expect(isNewerVersion("1.21.10", "1.21.9")).toBe(true);
    expect(isNewerVersion("26.1", "1.21.1")).toBe(true);
    expect(isNewerVersion("1.21", "1.21.0")).toBe(false);
    expect(isNewerVersion("1.20.1", "1.21.1")).toBe(false);
    expect(isNewerVersion("1.21.1", "1.21.1")).toBe(false);
  });

  it("says nothing about a snapshot or an unknown version", () => {
    expect(isNewerVersion("24w14a", "1.21.1")).toBe(false);
    expect(isNewerVersion("1.21.5-pre1", "1.21.1")).toBe(false);
    expect(isNewerVersion(null, "1.21.1")).toBe(false);
    expect(isNewerVersion("1.21.4", null)).toBe(false);
  });
});

describe("isValidWorldName", () => {
  it("takes 1 to 32 characters once trimmed", () => {
    expect(isValidWorldName("  Base ")).toBe(true);
    expect(isValidWorldName("   ")).toBe(false);
    expect(isValidWorldName("x".repeat(32))).toBe(true);
    expect(isValidWorldName("x".repeat(33))).toBe(false);
    expect(isValidWorldName("\u{1F3E0}".repeat(32))).toBe(true);
  });
});

describe("search", () => {
  it("finds a world by its name or its folder", () => {
    expect(worldMatches(WORLD, "rails")).toBe(true);
    expect(worldMatches(WORLD, "new world")).toBe(true);
    expect(worldMatches(WORLD, "  ")).toBe(true);
    expect(worldMatches(WORLD, "skyblock")).toBe(false);
  });

  it("finds a backup by its world's name now and then, its folder or its file", () => {
    expect(backupMatches(BACKUP, "sails")).toBe(true);
    expect(backupMatches(BACKUP, "2026-10-22")).toBe(true);
    expect(backupMatches({ ...BACKUP, name: null }, "main", "Main base")).toBe(
      true,
    );
    expect(backupMatches(BACKUP, "skyblock")).toBe(false);
  });
});

describe("row lines", () => {
  it("says how long the world was played", () => {
    expect(playedLine(null)).toBeNull();
    expect(playedLine(20)).toBe("Played under a minute");
    expect(playedLine(46 * 3600)).toBe("46 hours played");
    expect(playedLine(3600)).toBe("1 hour played");
  });

  it("says when the world was last backed up by the day", () => {
    const now = new Date(2026, 9, 25, 14, 0);
    const at = (date: Date) => date.getTime() / 1000;
    expect(backedUpLine(at(new Date(2026, 9, 25, 0, 5)), now)).toBe(
      "Backed up today",
    );
    expect(backedUpLine(at(new Date(2026, 9, 24, 23, 59)), now)).toBe(
      "Backed up yesterday",
    );
    expect(backedUpLine(at(new Date(2026, 9, 12, 9)), now)).toMatch(/12/);
    expect(backedUpLine(at(new Date(2025, 8, 2)), now)).toMatch(/2025/);
  });

  it("picks the newest backup of the world's folder", () => {
    const older = { ...BACKUP, file: "a.zip", madeAt: 5 };
    const newer = { ...BACKUP, file: "b.zip", madeAt: 9 };
    const other = { ...BACKUP, file: "c.zip", folder: "Other", madeAt: 20 };
    expect(newestBackupOf([older, other, newer], "New World")).toBe(newer);
    expect(newestBackupOf([other], "New World")).toBeNull();
  });
});

describe("sizeLabel", () => {
  it("reads like a file manager", () => {
    expect(sizeLabel(1_400_000_000)).toBe("1.4 GB");
    expect(sizeLabel(12_400_000_000)).toBe("12 GB");
    expect(sizeLabel(212_300_000)).toBe("212 MB");
    expect(sizeLabel(4_000)).toBe("4 KB");
    expect(sizeLabel(0)).toBe("1 KB");
  });
});
