import { beforeEach, describe, expect, test, vi } from "vitest";
import { installContent, updateContent } from "./contents";
import {
  activeDownloads,
  detailOf,
  finishedLabel,
  getPendingDownloads,
  reasonOf,
  type DownloadEntry,
  type DownloadItem,
  type PendingDownload,
  type RunningDownload,
  type ShownRun,
} from "./downloads";
import { invoke } from "./invoke";

vi.mock("./invoke", () => ({ invoke: vi.fn() }));

interface Asked {
  command: string;
  answer: (value: unknown) => void;
  refuse: (error: unknown) => void;
}

const asked: Asked[] = [];

function settled(): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, 0));
}

function item(name: string, action: DownloadItem["action"]): DownloadItem {
  return { kind: "mod", action, name, file: `${name}.jar`, iconUrl: null };
}

function entry(
  status: DownloadEntry["status"],
  failure: string | null,
): DownloadEntry {
  return { ...item("jade", "install"), id: 1, status, failure, finishedAt: 0 };
}

function run(instance: string, more: number): RunningDownload {
  return {
    ...item("sodium", "update"),
    instance,
    more,
    running: true,
    step: "content",
    waiting: false,
    cancellable: true,
    progress: { done: 40, total: 100 },
  };
}

function waiting(
  id: number,
  instance: string,
  queued: boolean,
): PendingDownload {
  return { ...item(`mod-${id}`, "install"), id, instance, queued };
}

function pendingNames(): [string, boolean][] {
  return getPendingDownloads().map((waiting) => [waiting.name, waiting.queued]);
}

beforeEach(() => {
  asked.length = 0;
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(
    (command: string) =>
      new Promise((answer, refuse) => {
        asked.push({ command, answer, refuse });
      }),
  );
});

describe("detailOf", () => {
  test("names what is done with which file, and how many files come with it", () => {
    expect(detailOf(item("jade", "update"))).toBe("Update · jade.jar");
    expect(detailOf(item("jade", "install"), 2)).toBe(
      "Install · jade.jar and 2 more",
    );
  });
});

describe("reasonOf", () => {
  test("says why a download did not complete, in a few words", () => {
    expect(reasonOf(entry("failed", "network"))).toBe("No connection");
    expect(reasonOf(entry("failed", "disk-full"))).toBe("Disk full");
    expect(reasonOf(entry("interrupted", null))).toBe("Launcher was closed");
  });

  test("says nothing for a failure it has no words for, and for a download that went well", () => {
    expect(reasonOf(entry("failed", "something-new"))).toBeNull();
    expect(reasonOf(entry("failed", null))).toBeNull();
    expect(reasonOf(entry("completed", null))).toBeNull();
    expect(reasonOf(entry("cancelled", null))).toBeNull();
  });
});

describe("finishedLabel", () => {
  const now = new Date(2026, 9, 10, 21, 30);
  const at = (date: Date) => Math.floor(date.getTime() / 1000);

  test("names today and yesterday, and gives the day for anything older", () => {
    expect(finishedLabel(at(new Date(2026, 9, 10, 0, 5)), now)).toMatch(
      /^Today, /,
    );
    expect(finishedLabel(at(new Date(2026, 9, 9, 23, 55)), now)).toMatch(
      /^Yesterday, /,
    );
    const older = finishedLabel(at(new Date(2026, 9, 4, 18, 2)), now);
    expect(older).not.toMatch(/^(Today|Yesterday)/);
    expect(older).toContain("4");
    expect(older).not.toContain("2026");
  });

  test("gives the day with its year, and no time, once the year is another one", () => {
    const then = new Date(2025, 11, 31, 12, 0);
    const label = finishedLabel(at(then), now);
    expect(label).toContain("2025");
    expect(label).toBe(
      then.toLocaleDateString(undefined, {
        day: "numeric",
        month: "short",
        year: "numeric",
      }),
    );
  });
});

describe("activeDownloads", () => {
  const shown: ShownRun = {
    instance: "a",
    name: "Createrington",
    label: "Installing",
    progress: { label: "Preparing...", done: 0, total: 0 },
    cancellable: true,
  };

  test("lists a run the launcher reports with its progress and the files that come with it", () => {
    const [active] = activeDownloads([run("a", 2)], [], null);

    expect(active).toMatchObject({
      key: "run-a",
      instance: "a",
      name: "sodium",
      detail: "Update · sodium.jar and 2 more",
      queued: false,
      cancellable: true,
      progress: { label: "Downloading...", done: 40, total: 100 },
    });
  });

  test("shows the modpack while its run has not said yet what it downloads", () => {
    const active = activeDownloads([], [], shown);

    expect(active).toHaveLength(1);
    expect(active[0]).toMatchObject({
      kind: "modpack",
      name: "Createrington",
      detail: "Installing",
      queued: false,
    });
  });

  test("lists an instance once: its reported run stands for the announced one and for the modpack", () => {
    const active = activeDownloads([run("a", 0)], [waiting(1, "a", false)], {
      ...shown,
    });

    expect(active.map((download) => download.key)).toEqual(["run-a"]);
  });

  test("shows an announced download as preparing until the launcher reports it, with the queued ones last", () => {
    const active = activeDownloads(
      [],
      [waiting(1, "a", false), waiting(2, "a", true), waiting(3, "a", true)],
      shown,
    );

    expect(
      active.map((download) => [
        download.key,
        download.progress.label,
        download.queued,
        download.cancellable,
      ]),
    ).toEqual([
      ["pending-1", "Preparing...", false, true],
      ["pending-2", "Queued", true, false],
      ["pending-3", "Queued", true, false],
    ]);
  });

  test("lists the runs of other instances next to the one that is shown", () => {
    const active = activeDownloads([run("b", 0)], [], shown);

    expect(active.map((download) => download.key)).toEqual([
      "run-b",
      "shown-a",
    ]);
  });
});

describe("announced downloads", () => {
  test("a download is pending from the call to its answer, and queued while another one of the instance runs", async () => {
    const first = installContent(
      "a",
      "modrinth",
      "one",
      [],
      item("one", "install"),
    );
    const second = updateContent("a", "modrinth", "two", item("two", "update"));
    expect(pendingNames()).toEqual([
      ["one", false],
      ["two", true],
    ]);
    await settled();
    expect(asked.map((call) => call.command)).toEqual(["content_install"]);

    asked[0].answer({ installed: [], skipped: [] });
    await first;
    await settled();
    expect(pendingNames()).toEqual([["two", false]]);
    expect(asked.map((call) => call.command)).toEqual([
      "content_install",
      "content_update",
    ]);

    asked[1].refuse({ kind: "network", message: "No connection." });
    await expect(second).rejects.toMatchObject({ kind: "network" });
    expect(pendingNames()).toEqual([]);
  });

  test("a download nobody described is not listed", async () => {
    const answer = installContent("a", "modrinth", "one", []);
    expect(pendingNames()).toEqual([]);
    await settled();
    asked[0].answer({ installed: [], skipped: [] });
    await answer;
  });
});
