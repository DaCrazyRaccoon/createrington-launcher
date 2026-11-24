import { describe, expect, test, vi } from "vitest";
import { askedInvoke } from "@/test/asked";
import {
  invokeInTurn,
  isInTurn,
  onInstanceGone,
  openInstanceFolder,
  packSlug,
  refreshed,
  stopWaitingRuns,
  wasDropped,
  type Instance,
} from "./instances";

vi.mock("./invoke", () => ({ invoke: vi.fn() }));

const { asked, commands, settled } = askedInvoke();

describe("invokeInTurn", () => {
  test("runs the commands of an instance one at a time, in the order asked", async () => {
    const first = invokeInTurn<string>("content_switch", "a", { path: "x" });
    const second = invokeInTurn<string>("install_start", "a");
    const third = invokeInTurn<string>("content_remove", "a");
    await settled();
    expect(commands()).toEqual(["content_switch"]);
    expect(asked[0].args?.instance).toBe("a");

    asked[0].answer("one");
    await expect(first).resolves.toBe("one");
    await settled();
    expect(commands()).toEqual(["content_switch", "install_start"]);

    asked[1].answer("two");
    await expect(second).resolves.toBe("two");
    await settled();
    expect(commands()).toEqual([
      "content_switch",
      "install_start",
      "content_remove",
    ]);

    asked[2].answer("three");
    await expect(third).resolves.toBe("three");
  });

  test("a refused command does not hold up the next one", async () => {
    const first = invokeInTurn("content_switch", "a");
    const second = invokeInTurn<string>("content_switch", "a");
    await settled();

    asked[0].refuse({ kind: "content-missing", message: "gone" });
    await expect(first).rejects.toEqual({
      kind: "content-missing",
      message: "gone",
    });
    await settled();
    expect(asked).toHaveLength(2);

    asked[1].answer("done");
    await expect(second).resolves.toBe("done");
  });

  test("instances do not wait for each other", async () => {
    void invokeInTurn("content_switch", "a");
    void invokeInTurn("content_switch", "b");
    await settled();
    expect(asked.map((call) => call.args?.instance)).toEqual(["a", "b"]);
    asked[0].answer(null);
    asked[1].answer(null);
    await settled();
  });

  test("an instance is in turn until its last command has answered", async () => {
    expect(isInTurn("a")).toBe(false);
    void invokeInTurn("content_update", "a");
    void invokeInTurn("content_switch", "a");
    expect(isInTurn("a")).toBe(true);
    await settled();

    asked[0].answer(null);
    await settled();
    expect(isInTurn("a")).toBe(true);

    asked[1].answer(null);
    await settled();
    expect(isInTurn("a")).toBe(false);
  });

  test("a stop drops the waiting runs that can be stopped and nothing else", async () => {
    const running = invokeInTurn("content_update", "a", undefined, true);
    const waiting = invokeInTurn("content_install", "a", undefined, true);
    const flip = invokeInTurn<string>("content_switch", "a");
    await settled();

    stopWaitingRuns("a");
    const later = invokeInTurn<string>("content_update", "a", undefined, true);
    asked[0].refuse({
      kind: "cancelled",
      message: "The install was cancelled.",
    });
    await expect(running).rejects.toMatchObject({ kind: "cancelled" });
    await expect(waiting).rejects.toMatchObject({ kind: "cancelled" });
    await settled();
    expect(commands()).toEqual(["content_update", "content_switch"]);

    asked[1].answer("flipped");
    await expect(flip).resolves.toBe("flipped");
    await settled();
    expect(commands()).toEqual([
      "content_update",
      "content_switch",
      "content_update",
    ]);

    asked[2].answer("updated");
    await expect(later).resolves.toBe("updated");
  });

  test("a stop with nothing in turn does not touch the next run", async () => {
    stopWaitingRuns("a");
    const run = invokeInTurn<string>("content_install", "a", undefined, true);
    await settled();
    expect(commands()).toEqual(["content_install"]);
    asked[0].answer("installed");
    await expect(run).resolves.toBe("installed");
  });
});

describe("refreshed", () => {
  const described: Instance = {
    id: "a",
    name: "Createrington Rails 'n Sails",
    origin: { source: "createrington", slug: "createrington" },
    createdAt: 1_790_000_000,
    project: {
      name: "Createrington Rails 'n Sails",
      summary: "A third season",
      iconUrl: "https://media.forgecdn.net/avatars/pack.png",
      url: "https://www.curseforge.com/minecraft/modpacks/createrington",
    },
  };
  const undescribed: Instance = {
    ...described,
    name: "Createrington",
    project: null,
  };
  const other: Instance = { ...undescribed, id: "b", name: "Other" };

  test("takes the listed instance once the app has described it", () => {
    expect(refreshed(undescribed, [described])).toBe(described);
  });

  test("keeps the very instance that is shown when nothing about it changed", () => {
    const again: Instance = {
      ...described,
      project: described.project && { ...described.project },
    };
    expect(refreshed(described, [again])).toBe(described);
    expect(refreshed(undescribed, [{ ...undescribed }])).toBe(undescribed);
  });

  test("follows a new icon, summary or page of the project", () => {
    const changes = [
      { iconUrl: null },
      { summary: null },
      { url: "https://www.curseforge.com/minecraft/modpacks/renamed" },
      { name: "Renamed on CurseForge" },
    ];
    for (const change of changes) {
      const now: Instance = {
        ...described,
        project: described.project && { ...described.project, ...change },
      };
      expect(refreshed(described, [now])).toBe(now);
    }
    expect(refreshed(described, [undescribed])).toBe(undescribed);
  });

  test("follows a new slug of the pack", () => {
    const now: Instance = {
      ...described,
      origin: { source: "createrington", slug: "test-server" },
    };
    expect(refreshed(described, [now])).toBe(now);
  });

  test("tells a custom instance by its game", () => {
    const custom: Instance = {
      ...undescribed,
      origin: { source: "custom", minecraftVersion: "1.21.1", loader: null },
    };
    const same: Instance = { ...custom, origin: { ...custom.origin } };
    const other: Instance = {
      ...custom,
      origin: { source: "custom", minecraftVersion: "1.19", loader: null },
    };
    expect(refreshed(custom, [same])).toBe(custom);
    expect(refreshed(custom, [other])).toBe(other);
    expect(refreshed(custom, [undescribed])).toBe(undescribed);
    expect(refreshed(undescribed, [custom])).toBe(custom);
  });

  test("tells a Modrinth instance by its pack's ids", () => {
    const known: Instance = {
      ...undescribed,
      origin: { source: "modrinth", projectId: "1KVo5zza", versionId: "v1" },
    };
    const same: Instance = { ...known, origin: { ...known.origin } };
    const newer: Instance = {
      ...known,
      origin: { source: "modrinth", projectId: "1KVo5zza", versionId: "v2" },
    };
    const unknown: Instance = {
      ...known,
      origin: { source: "modrinth", projectId: null, versionId: null },
    };
    expect(refreshed(known, [same])).toBe(known);
    expect(refreshed(known, [newer])).toBe(newer);
    expect(refreshed(known, [unknown])).toBe(unknown);
    expect(refreshed(unknown, [{ ...unknown }])).toBe(unknown);
    expect(refreshed(known, [undescribed])).toBe(undescribed);
  });

  test("stays on the shown instance whatever the order of the list", () => {
    expect(refreshed(undescribed, [other, described])).toBe(described);
    expect(refreshed(undescribed, [other, { ...undescribed }])).toBe(
      undescribed,
    );
  });

  test("changes nothing when the shown instance is not listed or none is shown", () => {
    expect(refreshed(described, [other])).toBe(described);
    expect(refreshed(described, [])).toBe(described);
    expect(refreshed(null, [described])).toBeNull();
  });
});

describe("openInstanceFolder", () => {
  test("opens the folder of the instance without waiting for a run of it", async () => {
    const install = invokeInTurn<string>("install_start", "folder");
    await settled();

    const opened = openInstanceFolder("folder");
    await settled();

    expect(commands()).toEqual(["install_start", "instance_folder_open"]);
    expect(asked[1].args?.instance).toBe("folder");
    asked[1].answer(undefined);
    await expect(opened).resolves.toBeUndefined();

    asked[0].answer("installed");
    await expect(install).resolves.toBe("installed");
  });
});

describe("onInstanceGone", () => {
  test("names the instance a command no longer finds, and nothing else", async () => {
    const gone: string[] = [];
    const stop = onInstanceGone((instance) => gone.push(instance));
    const missing = openInstanceFolder("missing");
    const refused = openInstanceFolder("busy");
    await settled();

    asked[0].refuse({ kind: "unknown-instance", message: "gone" });
    await expect(missing).rejects.toEqual({
      kind: "unknown-instance",
      message: "gone",
    });
    asked[1].refuse({ kind: "in-progress", message: "running" });
    await expect(refused).rejects.toEqual({
      kind: "in-progress",
      message: "running",
    });
    expect(gone).toEqual(["missing"]);

    stop();
    const later = openInstanceFolder("missing");
    await settled();
    asked[2].refuse({ kind: "unknown-instance", message: "gone" });
    await expect(later).rejects.toBeDefined();
    expect(gone).toEqual(["missing"]);
  });
});

describe("wasDropped", () => {
  test("tells a run that a stop dropped while it waited from one that was cancelled while it ran", async () => {
    const cancelled = {
      kind: "cancelled",
      message: "The install was cancelled.",
    };
    const running = invokeInTurn("content_update", "a", undefined, true);
    const waiting = invokeInTurn("content_install", "a", undefined, true);
    await settled();

    stopWaitingRuns("a");
    asked[0].refuse(cancelled);
    const ran: unknown = await running.catch((error: unknown) => error);
    const waited: unknown = await waiting.catch((error: unknown) => error);
    await settled();

    expect(ran).toBe(cancelled);
    expect(wasDropped(ran)).toBe(false);
    expect(waited).toEqual(cancelled);
    expect(wasDropped(waited)).toBe(true);
    expect(commands()).toEqual(["content_update"]);
  });
});

describe("packSlug", () => {
  const ours: Instance = {
    id: "a",
    name: "Createrington",
    origin: { source: "createrington", slug: "test-server" },
    createdAt: 0,
    project: null,
  };

  test("is the slug of one of our own packs", () => {
    expect(packSlug(ours)).toBe("test-server");
  });

  test("is nothing for an instance of another pack or a custom one", () => {
    expect(
      packSlug({
        ...ours,
        origin: { source: "modrinth", projectId: "1KVo5zza", versionId: "v1" },
      }),
    ).toBeNull();
    expect(
      packSlug({
        ...ours,
        origin: { source: "custom", minecraftVersion: "1.21.1", loader: null },
      }),
    ).toBeNull();
  });
});
