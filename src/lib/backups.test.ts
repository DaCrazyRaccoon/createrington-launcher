import { listen } from "@tauri-apps/api/event";
import { describe, expect, it, vi } from "vitest";
import {
  backedUpText,
  backupProblemText,
  backupsKey,
  keptLabel,
  onBackingUp,
  worldsLabel,
} from "./backups";

vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

describe("labels", () => {
  it("count backups and worlds", () => {
    expect(keptLabel(1)).toBe("1 backup");
    expect(keptLabel(5)).toBe("5 backups");
    expect(worldsLabel(1)).toBe("1 world");
    expect(worldsLabel(3)).toBe("3 worlds");
  });

  it("say what was backed up and what was not", () => {
    expect(
      backedUpText({ worlds: 2, failed: 0, problem: null }, "Createrington"),
    ).toBe("2 worlds of Createrington");
    const problem = "The backup could not be made.";
    expect(
      backupProblemText({ worlds: 0, failed: 0, problem }, "Createrington"),
    ).toBe("Could not back up the worlds of Createrington. " + problem);
    expect(
      backupProblemText({ worlds: 0, failed: 1, problem }, "Createrington"),
    ).toBe("Could not back up 1 world of Createrington. " + problem);
    expect(
      backupProblemText({ worlds: 2, failed: 1, problem }, "Createrington"),
    ).toBe(
      "2 worlds of Createrington were backed up, 1 world was not. " + problem,
    );
    expect(
      backupProblemText({ worlds: 1, failed: 2, problem }, "Createrington"),
    ).toBe(
      "1 world of Createrington was backed up, 2 worlds were not. " + problem,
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

describe("onBackingUp", () => {
  it("counts the worlds being backed up for its own instance only", async () => {
    let tell: (event: { payload: unknown }) => void = () => undefined;
    vi.mocked(listen).mockImplementation((_, handler) => {
      tell = handler as typeof tell;
      return Promise.resolve(() => undefined);
    });
    const heard: number[] = [];

    const stop = onBackingUp("a", (worlds) => heard.push(worlds));
    await Promise.resolve();
    tell({ payload: { instance: "a", worlds: 2 } });
    tell({ payload: { instance: "b", worlds: 5 } });
    tell({ payload: { instance: "a", worlds: 0 } });
    stop();

    expect(vi.mocked(listen).mock.calls[0][0]).toBe("backing-up");
    expect(heard).toEqual([2, 0]);
  });
});
