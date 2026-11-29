import { describe, expect, test, vi } from "vitest";
import { askedInvoke } from "@/test/asked";
import { installContent, updateContent } from "./contents";
import {
  activeDownloads,
  detailOf,
  downloadKindLabel,
  downloadKindOf,
  downloadsLabel,
  finishedLabel,
  onPendingDownloads,
  pendingDownloadsNow,
  reasonOf,
  reportedInstance,
  type DownloadEntry,
  type DownloadItem,
  type PendingDownload,
  type RunningDownload,
  type ShownRun,
} from "./downloads";
import { cancelInstall, type InstallFailureKind } from "./install";
import { labelOnly } from "./mainAction";

vi.mock("./invoke", () => ({ invoke: vi.fn() }));

const { asked, commands, settled } = askedInvoke();

function item(name: string, action: DownloadItem["action"]): DownloadItem {
  return { kind: "mod", action, name, file: `${name}.jar`, iconUrl: null };
}

function entry(
  status: DownloadEntry["status"],
  failure: DownloadEntry["failure"],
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
    waiting: null,
    cancellable: true,
    progress: { done: 40, total: 100, filesDone: 1, filesTotal: 3 },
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
  return pendingDownloadsNow().map((waiting) => [waiting.name, waiting.queued]);
}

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
    expect(reasonOf(entry("failed", "refused"))).toBe("Download refused");
    expect(reasonOf(entry("failed", "no-pack"))).toBe("No release yet");
    expect(reasonOf(entry("failed", "pack-gone"))).toBe(
      "Modpack no longer offered",
    );
    expect(reasonOf(entry("interrupted", null))).toBe("Launcher was closed");
  });

  test("says nothing for a failure it has no words for, and for a download that went well", () => {
    const newer = "something-new" as InstallFailureKind;
    expect(reasonOf(entry("failed", newer))).toBeNull();
    expect(reasonOf(entry("failed", null))).toBeNull();
    expect(reasonOf(entry("completed", null))).toBeNull();
    expect(reasonOf(entry("cancelled", null))).toBeNull();
  });
});

describe("downloadKindLabel", () => {
  test("names a download as the content kind it is, and Other for the rest", () => {
    expect(downloadKindLabel("modpack")).toBe("Modpack");
    expect(downloadKindLabel("mod")).toBe("Mod");
    expect(downloadKindLabel("resourcepack")).toBe("Resource pack");
    expect(downloadKindLabel("shader")).toBe("Shader");
    expect(downloadKindLabel("other")).toBe("Other");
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
    progress: labelOnly("Preparing"),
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
      progress: { label: "Downloading", done: 40, total: 100 },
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
      ["pending-1", "Preparing", false, true],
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

describe("downloadsLabel", () => {
  test("names what runs, what waits and how far the first run is", () => {
    expect(downloadsLabel([])).toBe("Downloads");
    expect(downloadsLabel(activeDownloads([run("a", 0)], [], null))).toBe(
      "Downloads, 1 running, 40%",
    );
    expect(
      downloadsLabel(
        activeDownloads(
          [run("a", 0), run("b", 0)],
          [waiting(1, "a", true)],
          null,
        ),
      ),
    ).toBe("Downloads, 2 running, 1 waiting, 40%");
  });
});

describe("announced downloads", () => {
  test("a download is pending from the call to its answer, and queued while another one of the instance runs", async () => {
    const first = installContent(
      "a",
      "modrinth",
      "one",
      null,
      [],
      item("one", "install"),
    );
    const second = updateContent("a", "modrinth", "two", item("two", "update"));
    expect(pendingNames()).toEqual([
      ["one", false],
      ["two", true],
    ]);
    await settled();
    expect(commands()).toEqual(["content_install"]);

    asked[0].answer({ installed: [], skipped: [] });
    await first;
    await settled();
    expect(pendingNames()).toEqual([["two", false]]);
    expect(commands()).toEqual(["content_install", "content_update"]);

    asked[1].refuse({ kind: "network", message: "No connection." });
    await expect(second).rejects.toMatchObject({ kind: "network" });
    expect(pendingNames()).toEqual([]);
  });

  test("a download nobody described is not listed", async () => {
    const answer = installContent("a", "modrinth", "one", null, []);
    expect(pendingNames()).toEqual([]);
    await settled();
    asked[0].answer({ installed: [], skipped: [] });
    await answer;
  });

  test("a queued download that Cancel drops is handed to the history, the cancelled run is not", async () => {
    const running = updateContent(
      "a",
      "modrinth",
      "one",
      item("one", "update"),
    );
    const queued = updateContent("a", "modrinth", "two", item("two", "update"));
    await settled();
    expect(commands()).toEqual(["content_update"]);

    const stopped = cancelInstall("a");
    await settled();
    const cancel = asked.find((call) => call.command === "install_cancel");
    cancel?.answer(true);
    await stopped;
    asked[0].refuse({
      kind: "cancelled",
      message: "The install was cancelled.",
    });
    await expect(running).rejects.toMatchObject({ kind: "cancelled" });
    await expect(queued).rejects.toMatchObject({ kind: "cancelled" });
    await settled();

    const dropped = asked.filter(
      (call) => call.command === "downloads_dropped",
    );
    expect(dropped.map((call) => call.args)).toEqual([
      { item: item("two", "update") },
    ]);
    expect(pendingNames()).toEqual([]);
    expect(
      asked.filter((call) => call.command === "content_update"),
    ).toHaveLength(1);
  });
});

describe("reportedInstance", () => {
  test("remembers that the launcher reported the run of the shown instance until its work ends", () => {
    expect(reportedInstance(null, "a", true, [])).toBeNull();
    expect(reportedInstance(null, "a", true, [run("a", 0)])).toBe("a");
    expect(reportedInstance("a", "a", true, [])).toBe("a");
    expect(reportedInstance("a", "a", false, [])).toBeNull();
  });

  test("forgets it when another instance is shown, also while that one is working", () => {
    expect(reportedInstance("a", "b", true, [])).toBeNull();
    expect(reportedInstance("a", "b", true, [run("a", 0)])).toBeNull();
    expect(reportedInstance("a", "b", true, [run("b", 0)])).toBe("b");
  });
});

describe("downloadKindOf", () => {
  test("keeps the kinds the Downloads list has a name for", () => {
    expect(downloadKindOf("modpack")).toBe("modpack");
    expect(downloadKindOf("mod")).toBe("mod");
    expect(downloadKindOf("resourcepack")).toBe("resourcepack");
    expect(downloadKindOf("shader")).toBe("shader");
  });

  test("files every other kind of content under other", () => {
    expect(downloadKindOf("datapack")).toBe("other");
    expect(downloadKindOf("")).toBe("other");
    expect(downloadKindLabel(downloadKindOf("datapack"))).toBe("Other");
  });
});

describe("onPendingDownloads", () => {
  test("tells its listeners each time the waiting downloads change, until it lets go", async () => {
    const seen: [string, boolean][][] = [];
    const stop = onPendingDownloads(() => seen.push(pendingNames()));
    const ahead = updateContent("a", "modrinth", "zero");
    const answer = installContent(
      "a",
      "modrinth",
      "one",
      null,
      [],
      item("one", "install"),
    );
    expect(seen).toEqual([[["one", true]]]);

    await settled();
    asked[0].answer({ installed: [], skipped: [] });
    await ahead;
    await settled();
    expect(seen).toEqual([[["one", true]], [["one", false]]]);

    stop();
    asked[1].answer({ installed: [], skipped: [] });
    await answer;
    expect(pendingNames()).toEqual([]);
    expect(seen).toHaveLength(2);
  });
});
