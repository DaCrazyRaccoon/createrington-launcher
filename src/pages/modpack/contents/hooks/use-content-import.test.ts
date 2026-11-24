import { act, waitFor } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { ImportFile } from "@/lib/contentImport";
import { deferred, fails, type Args, type Commands } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { useContentImport } from "./use-content-import";

const CHOOSE = "plugin:dialog|open";
const SODIUM_PATH = "C:/Downloads/sodium.jar";
const JADE_PATH = "C:/Downloads/jade.jar";

function fileAt(path: string, adds = true): ImportFile {
  const base = {
    path,
    fileName: path.slice(path.lastIndexOf("/") + 1),
    size: 1024,
    title: path,
    version: null,
    project: null,
  };
  return adds
    ? { ...base, verdict: "add", folder: "mods", replaces: null }
    : { ...base, verdict: "installed", at: "mods/held.jar" };
}

function planned({ paths }: Args): ImportFile[] {
  return (paths as string[]).map((path) => fileAt(path));
}

function renderImport(commands: Commands = {}) {
  const onReload = vi.fn();
  const onAdded = vi.fn();
  const rendered = renderHookWith(
    () =>
      useContentImport({
        instance: "pack",
        track: (operation) => operation,
        onReload,
        onAdded,
      }),
    { content_import_plan: planned, ...commands },
  );
  return { ...rendered, onReload, onAdded };
}

describe("useContentImport, reading files", () => {
  test("asks what adding the files would do, and can add once it knows", async () => {
    const { result, backend } = renderImport();

    act(() => result.current.take([SODIUM_PATH]));
    expect(result.current.reading).toBe(true);
    expect(result.current.canAdd).toBe(false);

    await waitFor(() => expect(result.current.reading).toBe(false));
    expect(result.current.files).toEqual([fileAt(SODIUM_PATH)]);
    expect(result.current.canAdd).toBe(true);
    expect(backend.argsOf("content_import_plan")).toEqual([
      { instance: "pack", paths: [SODIUM_PATH] },
    ]);
  });

  test("plans files that come later together with the earlier ones, each once", async () => {
    const { result, backend } = renderImport();
    act(() => result.current.take([SODIUM_PATH]));
    await waitFor(() => expect(result.current.files).toHaveLength(1));

    act(() => result.current.take([JADE_PATH, SODIUM_PATH]));

    await waitFor(() => expect(result.current.files).toHaveLength(2));
    expect(backend.argsOf("content_import_plan")[1]).toEqual({
      instance: "pack",
      paths: [SODIUM_PATH, JADE_PATH],
    });
  });

  test("takes the files the player chose in the file dialog, and none when it was closed", async () => {
    const { result, backend } = renderImport({ [CHOOSE]: null });

    act(() => result.current.choose());
    await waitFor(() => expect(backend.argsOf(CHOOSE)).toHaveLength(1));
    await act(async () => undefined);
    expect(backend.argsOf("content_import_plan")).toEqual([]);

    backend.answer(CHOOSE, [JADE_PATH]);
    act(() => result.current.choose());

    await waitFor(() =>
      expect(result.current.files).toEqual([fileAt(JADE_PATH)]),
    );
  });

  test("cannot add when no file would be added", async () => {
    const { result, backend } = renderImport({
      content_import_plan: [fileAt(SODIUM_PATH, false)],
    });
    act(() => result.current.take([SODIUM_PATH]));
    await waitFor(() => expect(result.current.files).toHaveLength(1));

    act(() => result.current.add());

    expect(result.current.canAdd).toBe(false);
    expect(result.current.adding).toBe(false);
    expect(backend.argsOf("content_import")).toEqual([]);
  });

  test("says in the words Rust gave why the files could not be read, until dismissed", async () => {
    const { result, backend } = renderImport({
      content_import_plan: fails({ kind: "io", message: "The disk is gone." }),
    });

    act(() => result.current.take([SODIUM_PATH]));
    await waitFor(() =>
      expect(result.current.failure).toBe("The disk is gone."),
    );
    expect(result.current.reading).toBe(false);
    expect(result.current.files).toBeNull();

    act(() => result.current.dismissFailure());
    expect(result.current.failure).toBeNull();

    backend.answer("content_import_plan", () => Promise.reject(new Error("x")));
    act(() => result.current.take([JADE_PATH]));
    await waitFor(() =>
      expect(result.current.failure).toBe("The files could not be read."),
    );
  });

  test("drops the answer of a plan that a newer one replaced", async () => {
    const slow = deferred<ImportFile[]>();
    const { result } = renderImport({
      content_import_plan: ({ paths }: Args) =>
        (paths as string[]).length === 1 ? slow.promise : planned({ paths }),
    });
    act(() => result.current.take([SODIUM_PATH]));
    act(() => result.current.take([JADE_PATH]));
    await waitFor(() => expect(result.current.files).toHaveLength(2));

    await act(async () => slow.resolve([fileAt(SODIUM_PATH)]));

    expect(result.current.files).toHaveLength(2);
    expect(result.current.reading).toBe(false);
  });
});

describe("useContentImport, adding", () => {
  test("adds every planned file and says that it did", async () => {
    const added = deferred<{ installed: string[]; skipped: string[] }>();
    const { result, backend, onAdded, onReload } = renderImport({
      content_import: () => added.promise,
    });
    act(() => result.current.take([SODIUM_PATH, JADE_PATH]));
    await waitFor(() => expect(result.current.canAdd).toBe(true));

    act(() => result.current.add());
    expect(result.current.adding).toBe(true);
    act(() => result.current.take(["C:/Downloads/late.jar"]));
    await waitFor(() =>
      expect(backend.argsOf("content_import")).toEqual([
        { instance: "pack", paths: [SODIUM_PATH, JADE_PATH] },
      ]),
    );
    expect(backend.argsOf("content_import_plan")).toHaveLength(1);

    await act(async () =>
      added.resolve({ installed: ["mods/sodium.jar"], skipped: [] }),
    );

    expect(onAdded).toHaveBeenCalledTimes(1);
    expect(onReload).not.toHaveBeenCalled();
    expect(result.current.adding).toBe(false);
  });

  test("says why the files could not be added, lists again and plans them once more", async () => {
    const { result, backend, onAdded, onReload } = renderImport({
      content_import: fails({
        kind: "io",
        message: "The mods folder is locked.",
      }),
    });
    act(() => result.current.take([SODIUM_PATH]));
    await waitFor(() => expect(result.current.canAdd).toBe(true));

    act(() => result.current.add());

    await waitFor(() =>
      expect(result.current.failure).toBe("The mods folder is locked."),
    );
    expect(onReload).toHaveBeenCalledTimes(1);
    expect(onAdded).not.toHaveBeenCalled();
    await waitFor(() =>
      expect(backend.argsOf("content_import_plan")).toHaveLength(2),
    );
    await waitFor(() => expect(result.current.adding).toBe(false));
    await waitFor(() => expect(result.current.reading).toBe(false));
  });
});
