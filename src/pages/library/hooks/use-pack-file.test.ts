import { emit } from "@tauri-apps/api/event";
import { act, waitFor } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { Instance } from "@/lib/instances";
import type { PackFilePreview } from "@/lib/modpacks";
import { deferred, fails, type Args, type Commands } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { usePackFile } from "./use-pack-file";

const FILE = "C:/Downloads/Cogs & Steam 2.1.0.mrpack";
const OTHER_FILE = "C:/Downloads/Skyblock.zip";
const CHOOSE = "plugin:dialog|open";

const PREVIEW: PackFilePreview = {
  site: "modrinth",
  name: "Cogs & Steam",
  version: "2.1.0",
  game: {
    minecraftVersion: "1.21.1",
    loader: "neoforge",
    loaderVersion: "21.1.222",
  },
  files: 212,
};

const OTHER_PREVIEW: PackFilePreview = { ...PREVIEW, name: "Skyblock" };

const ADDED: Instance = {
  id: "cogs-steam",
  name: "Cogs & Steam",
  origin: { source: "modrinth", projectId: null, versionId: null },
  createdAt: 0,
  project: null,
};

const DAMAGED = { kind: "pack", message: "The file is not a zip archive." };

function start(commands: Commands = {}) {
  const onCreated = vi.fn(() => Promise.resolve());
  const hook = renderHookWith(() => usePackFile(true, onCreated), {
    [CHOOSE]: FILE,
    pack_file_peek: PREVIEW,
    ...commands,
  });
  return { ...hook, onCreated };
}

async function chosen(commands: Commands = {}) {
  const hook = start(commands);
  act(() => hook.result.current.choose());
  await waitFor(() => expect(hook.result.current.preview).not.toBeNull());
  return hook;
}

async function listening() {
  await act(async () => {
    await new Promise((done) => setTimeout(done, 0));
  });
}

describe("usePackFile", () => {
  test("reads the chosen file and shows what it says of itself", async () => {
    const peek = deferred<PackFilePreview>();
    const { result, backend } = start({ pack_file_peek: () => peek.promise });

    act(() => result.current.choose());
    await waitFor(() => expect(result.current.path).toBe(FILE));
    expect(result.current.reading).toBe(true);
    expect(result.current.preview).toBeNull();

    await act(async () => peek.resolve(PREVIEW));

    expect(result.current.reading).toBe(false);
    expect(result.current.preview).toEqual(PREVIEW);
    expect(backend.argsOf("pack_file_peek")).toEqual([{ path: FILE }]);
  });

  test("takes the first file dropped on the window like a chosen one", async () => {
    const { result } = start();
    await listening();

    await act(() =>
      emit("tauri://drag-drop", {
        paths: [OTHER_FILE, FILE],
        position: { x: 1, y: 1 },
      }),
    );

    await waitFor(() => expect(result.current.preview).toEqual(PREVIEW));
    expect(result.current.path).toBe(OTHER_FILE);
  });

  test("refuses a file that is not a modpack without reading it", async () => {
    const { result, backend } = await chosen();
    backend.answer(CHOOSE, "C:/Downloads/notes.txt");

    act(() => result.current.choose());

    await waitFor(() =>
      expect(result.current.failure).toBe("This file is not a modpack."),
    );
    expect(result.current.path).toBeNull();
    expect(result.current.preview).toBeNull();
    expect(backend.argsOf("pack_file_peek")).toEqual([{ path: FILE }]);

    act(() => result.current.dismissFailure());
    expect(result.current.failure).toBeNull();
  });

  test("forgets a file that cannot be read and says why in the words Rust gave", async () => {
    const { result } = start({ pack_file_peek: fails(DAMAGED) });

    act(() => result.current.choose());

    await waitFor(() =>
      expect(result.current.failure).toBe("The file is not a zip archive."),
    );
    expect(result.current.path).toBeNull();
    expect(result.current.reading).toBe(false);
  });

  test("keeps the file it has when the file dialog is closed without a pick", async () => {
    const { result, backend } = await chosen();
    backend.answer(CHOOSE, null);

    act(() => result.current.choose());
    await waitFor(() => expect(backend.argsOf(CHOOSE)).toHaveLength(2));
    await act(async () => undefined);

    expect(result.current.path).toBe(FILE);
    expect(result.current.preview).toEqual(PREVIEW);
  });

  test("shows the file picked last, whichever is read first, and nothing once it is cleared", async () => {
    const slow = deferred<PackFilePreview>();
    const { result, backend } = start({
      pack_file_peek: ({ path }: Args) =>
        path === FILE ? slow.promise : OTHER_PREVIEW,
    });
    act(() => result.current.choose());
    await waitFor(() => expect(result.current.path).toBe(FILE));

    backend.answer(CHOOSE, OTHER_FILE);
    act(() => result.current.choose());
    await waitFor(() => expect(result.current.preview).toEqual(OTHER_PREVIEW));
    await act(async () => slow.resolve(PREVIEW));

    expect(result.current.path).toBe(OTHER_FILE);
    expect(result.current.preview).toEqual(OTHER_PREVIEW);
    expect(result.current.reading).toBe(false);

    act(() => result.current.clear());

    expect(result.current.path).toBeNull();
    expect(result.current.preview).toBeNull();
  });

  test("adds the file as an instance, once, and hands the instance on", async () => {
    const added = deferred<Instance>();
    const { result, backend, onCreated } = await chosen({
      instance_import_pack_file: () => added.promise,
    });

    act(() => result.current.add());
    expect(result.current.adding).toBe(true);
    act(() => result.current.add());

    await act(async () => added.resolve(ADDED));

    expect(result.current.adding).toBe(false);
    expect(onCreated).toHaveBeenCalledWith(ADDED);
    expect(backend.argsOf("instance_import_pack_file")).toEqual([
      { path: FILE },
    ]);
  });

  test("adds nothing without a file, and says why a file could not be added", async () => {
    const { result, backend, onCreated } = start({
      instance_import_pack_file: fails(DAMAGED),
    });

    act(() => result.current.add());
    expect(result.current.adding).toBe(false);
    expect(backend.argsOf("instance_import_pack_file")).toEqual([]);

    act(() => result.current.choose());
    await waitFor(() => expect(result.current.preview).toEqual(PREVIEW));
    act(() => result.current.add());

    await waitFor(() =>
      expect(result.current.failure).toBe("The file is not a zip archive."),
    );
    expect(result.current.adding).toBe(false);
    expect(result.current.path).toBe(FILE);
    expect(onCreated).not.toHaveBeenCalled();
  });
});
