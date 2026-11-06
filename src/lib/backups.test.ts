import { describe, expect, it } from "vitest";
import {
  backedUpText,
  backupProblemText,
  backupsKey,
  keptLabel,
  worldsLabel,
} from "./backups";

describe("labels", () => {
  it("count backups and worlds", () => {
    expect(keptLabel(1)).toBe("1 backup");
    expect(keptLabel(5)).toBe("5 backups");
    expect(worldsLabel(1)).toBe("1 world");
    expect(worldsLabel(3)).toBe("3 worlds");
  });

  it("say what was backed up and what was not", () => {
    expect(backedUpText({ worlds: 2, problem: null }, "Createrington")).toBe(
      "2 worlds of Createrington",
    );
    expect(
      backupProblemText(
        { worlds: 0, problem: "The backup could not be made." },
        "Createrington",
      ),
    ).toBe(
      "Worlds of Createrington were not backed up. The backup could not be made.",
    );
  });
});

describe("backupsKey", () => {
  it("changes with the switch and the count", () => {
    const off = backupsKey({
      backupsOnExit: false,
      backupsKept: { count: 5, min: 1, max: 20 },
    });
    const on = backupsKey({
      backupsOnExit: true,
      backupsKept: { count: 5, min: 1, max: 20 },
    });
    const more = backupsKey({
      backupsOnExit: true,
      backupsKept: { count: 8, min: 1, max: 20 },
    });
    expect(new Set([off, on, more]).size).toBe(3);
  });
});
