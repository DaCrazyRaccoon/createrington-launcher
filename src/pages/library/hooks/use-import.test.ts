import { act, waitFor } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type {
  FoundInstance,
  ImportHolding,
  ImportSize,
  ImportStarted,
  LauncherScan,
  OtherLauncher,
} from "@/lib/importing";
import type { Instance } from "@/lib/instances";
import { deferred, fails, type Args, type Commands } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { useImport } from "./use-import";

const COGS: FoundInstance = {
  launcher: "modrinth",
  name: "Cogs & Steam",
  folder: "C:/ModrinthApp/profiles/Cogs & Steam",
  minecraftVersion: "1.21.1",
  loader: "neoforge-21.1.222",
  pack: null,
  existing: [],
  installs: false,
  lastPlayed: 200,
  worlds: 1,
  memoryMb: null,
  iconUrl: null,
};

const SKYBLOCK: FoundInstance = {
  ...COGS,
  name: "Skyblock",
  folder: "C:/ModrinthApp/profiles/Skyblock",
  lastPlayed: 50,
};

const OLD: FoundInstance = {
  ...COGS,
  launcher: "curseforge",
  name: "All the Mods",
  folder: "C:/curseforge/Instances/All the Mods",
  lastPlayed: 100,
};

const HOLDING: ImportHolding = {
  kind: "worlds",
  entries: ["saves"],
  count: 1,
  memoryMb: null,
  second: 0,
  off: 0,
  names: ["New World"],
};

const HELD: ImportHolding[] = [
  HOLDING,
  { ...HOLDING, kind: "options", entries: ["options.txt"], names: [] },
  { ...HOLDING, kind: "screenshots", entries: [], count: 0, names: [] },
  { ...HOLDING, kind: "mods", entries: ["mods"], count: null, names: [] },
  { ...HOLDING, kind: "other", entries: ["journeymap"], names: [] },
];

const SIZES: ImportSize[] = [{ kind: "worlds", bytes: 4096 }];

const STARTED: ImportStarted = {
  instance: {
    id: "cogs-steam",
    name: "Cogs & Steam",
    origin: { source: "custom", minecraftVersion: "1.21.1", loader: null },
    createdAt: 0,
    project: null,
  } as Instance,
  installs: false,
};

const UNREADABLE = { kind: "io", message: "The folder is locked." };

const FOUND: Record<OtherLauncher, FoundInstance[]> = {
  curseforge: [OLD],
  modrinth: [COGS, SKYBLOCK],
  prism: [],
};

function scanOf(found: Record<OtherLauncher, FoundInstance[]>) {
  return ({ launcher }: Args): LauncherScan => {
    const id = launcher as OtherLauncher;
    return { launcher: id, installed: true, found: found[id] };
  };
}

function resolved(): Promise<void> {
  return Promise.resolve();
}

function unnamed(): Promise<never> {
  return Promise.reject(new Error("no words"));
}

function start(commands: Commands = {}) {
  const onImported = vi.fn(resolved);
  const hook = renderHookWith(() => useImport(true, onImported), {
    import_scan: scanOf(FOUND),
    import_holdings: HELD,
    import_sizes: SIZES,
    ...commands,
  });
  return { ...hook, onImported };
}

async function scanned(commands: Commands = {}) {
  const hook = start(commands);
  await waitFor(() => expect(hook.result.current.source).not.toBeNull());
  return hook;
}

async function picked(commands: Commands = {}) {
  const hook = await scanned(commands);
  act(() => hook.result.current.pick(COGS));
  await waitFor(() => expect(hook.result.current.sizes).not.toBeNull());
  return hook;
}

describe("useImport, the scan", () => {
  test("scans nothing until the Import tab is open, and each launcher once from then on", async () => {
    const shown = { active: false };
    const { result, rerender, backend } = renderHookWith(
      () => useImport(shown.active, resolved),
      { import_scan: scanOf(FOUND) },
    );
    expect(backend.argsOf("import_scan")).toEqual([]);

    shown.active = true;
    rerender();
    await waitFor(() => expect(result.current.source).not.toBeNull());
    shown.active = false;
    rerender();
    shown.active = true;
    rerender();

    expect(backend.argsOf("import_scan")).toEqual([
      { launcher: "curseforge" },
      { launcher: "modrinth" },
      { launcher: "prism" },
    ]);
  });

  test("opens on the launcher that was played last, once every launcher has answered", async () => {
    const prism = deferred<LauncherScan>();
    const { result } = start({
      import_scan: (args: Args) =>
        args.launcher === "prism" ? prism.promise : scanOf(FOUND)(args),
    });
    await waitFor(() =>
      expect(result.current.scans.modrinth).not.toBeUndefined(),
    );
    expect(result.current.source).toBeNull();
    expect(result.current.shown).toBeNull();

    await act(async () =>
      prism.resolve({ launcher: "prism", installed: false, found: [] }),
    );

    expect(result.current.source).toBe("modrinth");
    expect(result.current.shown).toEqual([COGS, SKYBLOCK]);
  });

  test("opens on a modpack file when no launcher has an instance", async () => {
    const { result } = await scanned({
      import_scan: scanOf({ curseforge: [], modrinth: [], prism: [] }),
    });

    expect(result.current.source).toBe("file");
    expect(result.current.shown).toBeNull();
    expect(result.current.failure).toBeNull();
  });

  test("says that a launcher could not be read only while that launcher is shown", async () => {
    const { result } = await scanned({
      import_scan: (args: Args) =>
        args.launcher === "prism"
          ? Promise.reject(UNREADABLE)
          : scanOf(FOUND)(args),
    });
    expect(result.current.source).toBe("modrinth");
    expect(result.current.failure).toBeNull();

    act(() => result.current.setSource("prism"));

    expect(result.current.scans.prism).toBe("failed");
    expect(result.current.shown).toBeNull();
    expect(result.current.failure).toBe("The instances could not be read.");

    act(() => result.current.setSource("curseforge"));

    expect(result.current.shown).toEqual([OLD]);
    expect(result.current.failure).toBeNull();
  });

  test("narrows the instances by what is typed and forgets it with the next launcher", async () => {
    const { result } = await scanned();

    act(() => result.current.setQuery("sky"));
    expect(result.current.shown).toEqual([SKYBLOCK]);

    act(() => result.current.setSource("curseforge"));
    expect(result.current.query).toBe("");
    expect(result.current.shown).toEqual([OLD]);
  });
});

describe("useImport, a picked instance", () => {
  test("reads what the instance holds, then its sizes, and ticks what is there but the other files", async () => {
    const sizes = deferred<ImportSize[]>();
    const { result, backend } = await scanned({
      import_sizes: () => sizes.promise,
    });

    act(() => result.current.pick(COGS));
    expect(result.current.picked).toEqual(COGS);
    expect(result.current.holdings).toBeNull();

    await waitFor(() => expect(result.current.holdings).toEqual(HELD));
    expect([...result.current.ticked]).toEqual(["worlds", "options"]);
    expect(result.current.sizes).toBeNull();

    await act(async () => sizes.resolve(SIZES));
    expect(result.current.sizes).toEqual(SIZES);
    expect(backend.argsOf("import_holdings")).toEqual([
      { launcher: "modrinth", folder: COGS.folder },
    ]);
    expect(backend.argsOf("import_sizes")).toEqual([
      { launcher: "modrinth", folder: COGS.folder },
    ]);
  });

  test("says in the words Rust gave that the instance could not be read", async () => {
    const { result } = await scanned({ import_holdings: fails(UNREADABLE) });

    act(() => result.current.pick(COGS));

    await waitFor(() =>
      expect(result.current.failure).toBe("The folder is locked."),
    );
    expect(result.current.holdings).toBeNull();

    act(() => result.current.dismissFailure());
    expect(result.current.failure).toBeNull();
  });

  test("keeps what the instance holds when only its sizes cannot be measured", async () => {
    const { result } = await scanned({
      import_sizes: unnamed,
    });

    act(() => result.current.pick(COGS));

    await waitFor(() =>
      expect(result.current.failure).toBe("The instance could not be read."),
    );
    expect(result.current.holdings).toEqual(HELD);
    expect(result.current.sizes).toBeNull();
  });

  test("drops the answer for an instance once another one is picked", async () => {
    const slow = deferred<ImportHolding[]>();
    const { result } = await scanned({
      import_holdings: ({ folder }: Args) =>
        folder === COGS.folder ? slow.promise : [HOLDING],
    });

    act(() => result.current.pick(COGS));
    act(() => result.current.pick(SKYBLOCK));
    await waitFor(() => expect(result.current.sizes).toEqual(SIZES));

    await act(async () => slow.resolve(HELD));

    expect(result.current.picked).toEqual(SKYBLOCK);
    expect(result.current.holdings).toEqual([HOLDING]);
    expect([...result.current.ticked]).toEqual(["worlds"]);
  });

  test("drops the sizes of an instance that are measured after another one is picked", async () => {
    const slow = deferred<ImportSize[]>();
    const { result } = await scanned({
      import_sizes: ({ folder }: Args) =>
        folder === COGS.folder ? slow.promise : SIZES,
    });
    act(() => result.current.pick(COGS));
    await waitFor(() => expect(result.current.holdings).toEqual(HELD));

    act(() => result.current.pick(SKYBLOCK));
    await waitFor(() => expect(result.current.sizes).toEqual(SIZES));
    await act(async () => slow.resolve([{ kind: "worlds", bytes: 1 }]));

    expect(result.current.sizes).toEqual(SIZES);
  });

  test("going back forgets the instance and drops an answer still on its way", async () => {
    const slow = deferred<ImportHolding[]>();
    const { result } = await scanned({ import_holdings: () => slow.promise });
    act(() => result.current.pick(COGS));

    act(() => result.current.back());
    await act(async () => slow.resolve(HELD));

    expect(result.current.picked).toBeNull();
    expect(result.current.holdings).toBeNull();
    expect(result.current.sizes).toBeNull();
  });

  test("ticks a kind and takes the tick away again", async () => {
    const { result } = await picked();

    act(() => result.current.toggle("other"));
    expect([...result.current.ticked]).toEqual(["worlds", "options", "other"]);

    act(() => result.current.toggle("worlds"));
    expect([...result.current.ticked]).toEqual(["options", "other"]);
  });
});

describe("useImport, the start", () => {
  test("starts the import with what is ticked and hands on what Rust started", async () => {
    const answer = deferred<ImportStarted>();
    const { result, backend, onImported } = await picked({
      import_start: () => answer.promise,
    });

    act(() => result.current.start(null));
    expect(result.current.starting).toBe(true);
    act(() => result.current.start(null));

    await act(async () => answer.resolve(STARTED));

    expect(result.current.starting).toBe(false);
    expect(result.current.failure).toBeNull();
    expect(onImported).toHaveBeenCalledWith(STARTED);
    expect(backend.argsOf("import_start")).toEqual([
      {
        launcher: "modrinth",
        folder: COGS.folder,
        kinds: ["worlds", "options"],
        replaces: null,
      },
    ]);
  });

  test("names the instance the player picked to replace", async () => {
    const { result, backend } = await picked({ import_start: STARTED });

    await act(async () => result.current.start("the-one-they-have"));

    expect(backend.argsOf("import_start")).toEqual([
      expect.objectContaining({ replaces: "the-one-they-have" }),
    ]);
  });

  test("starts nothing before an instance is picked", async () => {
    const { result, backend } = await scanned({ import_start: STARTED });

    act(() => result.current.start(null));

    expect(result.current.starting).toBe(false);
    expect(backend.argsOf("import_start")).toEqual([]);
  });

  test("says why the import could not be started and can be started again", async () => {
    const { result, backend, onImported } = await picked({
      import_start: fails(UNREADABLE),
    });

    act(() => result.current.start(null));
    await waitFor(() =>
      expect(result.current.failure).toBe("The folder is locked."),
    );
    expect(result.current.starting).toBe(false);
    expect(onImported).not.toHaveBeenCalled();

    backend.answer("import_start", STARTED);
    act(() => result.current.start(null));

    expect(result.current.failure).toBeNull();
    await waitFor(() => expect(onImported).toHaveBeenCalledWith(STARTED));
  });

  test("says so in its own words when the failure is not one Rust named", async () => {
    const { result } = await picked({ import_start: unnamed });

    act(() => result.current.start(null));

    await waitFor(() =>
      expect(result.current.failure).toBe("The import could not be started."),
    );
    expect(result.current.starting).toBe(false);
  });
});
