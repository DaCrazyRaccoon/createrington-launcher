import { act, waitFor } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type {
  ContentHit,
  ContentPlan,
  PlannedDependency,
} from "@/lib/contents";
import { deferred, fails, type Commands } from "@/test/backend";
import {
  BLOCKED_FILE,
  FILTERS_OFFERED,
  JEI,
  JEI_FOUND,
  JEI_PLAN,
  SERVED_FILE,
  TWIN_FILE,
} from "@/test/content";
import { renderHookWith } from "@/test/render";
import { useAddContent, type AddStep } from "./use-add-content";

type Installed = { installed: string[]; skipped: string[] };

const TWIN_PLAN: ContentPlan = {
  ...JEI_PLAN,
  file: TWIN_FILE,
  project: { ...JEI, source: "modrinth", id: "u6dRKJwZ" },
};

const REQUIRED: PlannedDependency = {
  projectId: "419699",
  project: null,
  required: true,
  state: "install",
  file: { ...SERVED_FILE, projectId: "419699", id: "5200001" },
};

const OPTIONAL: PlannedDependency = {
  projectId: "250398",
  project: null,
  required: false,
  state: "install",
  file: { ...SERVED_FILE, projectId: "250398", id: "5200002" },
};

const DONE: Installed = { installed: ["mods/jei.jar"], skipped: [] };
const KEY = "curseforge:238222";

function renderAdding(commands: Commands) {
  const onStart = vi.fn();
  const onLostFailure = vi.fn();
  const reload = vi.fn();
  const contents = { items: [], reload };
  const rendered = renderHookWith(
    () =>
      useAddContent({
        instance: "pack",
        firstKind: "mod",
        firstSite: "curseforge",
        blockedSite: null,
        contents,
        track: (operation) => operation,
        onStart,
        onLostFailure,
      }),
    {
      content_search: JEI_FOUND,
      content_categories: [],
      content_filters: FILTERS_OFFERED,
      ...commands,
    },
  );
  return { ...rendered, onStart, onLostFailure, reload };
}

function stepOf(result: { current: { step: AddStep } }): AddStep["kind"] {
  return result.current.step.kind;
}

describe("useAddContent", () => {
  test("installs at once when the plan leaves nothing to choose", async () => {
    const planned = deferred<ContentPlan>();
    const installed = deferred<Installed>();
    const { result, backend, onStart } = renderAdding({
      content_plan_newest: () => planned.promise,
      content_install: () => installed.promise,
    });
    expect(result.current.busy).toBe(false);

    act(() => result.current.install(JEI));
    expect(result.current.step).toEqual({ kind: "planning", key: KEY });
    expect(result.current.busy).toBe(true);

    await act(async () => planned.resolve(JEI_PLAN));
    await waitFor(() =>
      expect(result.current.step).toEqual({ kind: "installing", key: KEY }),
    );
    expect(result.current.busy).toBe(true);
    expect(onStart).toHaveBeenCalledTimes(1);

    await act(async () => installed.resolve(DONE));
    await waitFor(() => expect(stepOf(result)).toBe("idle"));
    expect(result.current.busy).toBe(false);
    expect([...result.current.installedNow]).toEqual([KEY]);
    expect(backend.argsOf("content_install")).toEqual([
      {
        instance: "pack",
        source: "curseforge",
        fileId: "5101366",
        sha1: JEI_PLAN.file.sha1,
        chosen: [],
      },
    ]);
  });

  test("waits for the player when the plan has choices", async () => {
    const { result, backend } = renderAdding({
      content_plan_newest: { ...JEI_PLAN, dependencies: [REQUIRED, OPTIONAL] },
      content_install: DONE,
    });

    act(() => result.current.install(JEI));
    await waitFor(() => expect(stepOf(result)).toBe("confirming"));

    expect(result.current.busy).toBe(false);
    expect(result.current.step).toMatchObject({
      chosen: new Set(["419699"]),
    });
    expect(backend.argsOf("content_install")).toEqual([]);

    act(() => result.current.toggle("250398"));
    act(() => result.current.confirmInstall());
    await waitFor(() => expect(stepOf(result)).toBe("idle"));

    expect(backend.argsOf("content_install")).toMatchObject([
      { fileId: "5101366", chosen: ["419699", "250398"] },
    ]);
    expect([...result.current.installedNow]).toEqual([
      KEY,
      "curseforge:419699",
      "curseforge:250398",
    ]);
  });

  test("goes back to the search when the player turns the choices down", async () => {
    const { result, backend } = renderAdding({
      content_plan_newest: { ...JEI_PLAN, dependencies: [REQUIRED] },
    });
    act(() => result.current.install(JEI));
    await waitFor(() => expect(stepOf(result)).toBe("confirming"));

    act(() => result.current.cancelConfirmation());

    expect(stepOf(result)).toBe("idle");
    expect(backend.argsOf("content_install")).toEqual([]);
  });

  test("opens the manual steps for a file no site serves", async () => {
    const plan = { ...JEI_PLAN, file: BLOCKED_FILE, elsewhere: TWIN_FILE };
    const { result, backend, reload } = renderAdding({
      content_plan_newest: plan,
    });

    act(() => result.current.install(JEI));
    await waitFor(() => expect(stepOf(result)).toBe("manual"));

    expect(result.current.step).toEqual({ kind: "manual", key: KEY, plan });
    expect(result.current.busy).toBe(false);
    expect(backend.argsOf("content_install")).toEqual([]);

    act(() => result.current.closeManual());

    expect(stepOf(result)).toBe("idle");
    expect(reload).toHaveBeenCalledTimes(1);
  });

  test("installs the same file from the other site in place of a manual one", async () => {
    const { result, backend } = renderAdding({
      content_plan_newest: {
        ...JEI_PLAN,
        file: BLOCKED_FILE,
        elsewhere: TWIN_FILE,
      },
      content_plan: TWIN_PLAN,
      content_install: DONE,
    });
    act(() => result.current.install(JEI));
    await waitFor(() => expect(stepOf(result)).toBe("manual"));

    act(() => result.current.installElsewhere(TWIN_FILE));
    expect(result.current.step).toEqual({ kind: "planning", key: KEY });
    await waitFor(() =>
      expect(backend.argsOf("content_install")).toHaveLength(1),
    );
    await waitFor(() => expect(stepOf(result)).toBe("idle"));

    expect(backend.argsOf("content_plan")).toEqual([
      {
        instance: "pack",
        source: "modrinth",
        fileId: "8DKvKj0A",
        sha1: TWIN_FILE.sha1,
      },
    ]);
    expect(backend.argsOf("content_install")).toMatchObject([
      { source: "modrinth", fileId: "8DKvKj0A", sha1: TWIN_FILE.sha1 },
    ]);
    expect([...result.current.installedNow]).toEqual([
      KEY,
      "modrinth:u6dRKJwZ",
    ]);
  });

  test("says why a plan could not be made and lets the player try again", async () => {
    const { result } = renderAdding({
      content_plan_newest: fails({ kind: "network", message: "Offline." }),
    });

    act(() => result.current.install(JEI));
    await waitFor(() => expect(result.current.failure).toBe("Offline."));

    expect(stepOf(result)).toBe("idle");
    expect(result.current.busy).toBe(false);
  });

  test("says why an install failed", async () => {
    const { result, onLostFailure } = renderAdding({
      content_plan_newest: JEI_PLAN,
      content_install: fails({ kind: "io", message: "The disk is full." }),
    });

    act(() => result.current.install(JEI));
    await waitFor(() =>
      expect(result.current.failure).toBe("The disk is full."),
    );

    expect(stepOf(result)).toBe("idle");
    expect([...result.current.installedNow]).toEqual([]);
    expect(onLostFailure).not.toHaveBeenCalled();
  });

  test("hands a failure to the page when the dialog was closed meanwhile", async () => {
    const installed = deferred<Installed>();
    const { result, unmount, onLostFailure } = renderAdding({
      content_plan_newest: JEI_PLAN,
      content_install: () =>
        installed.promise.then(() =>
          Promise.reject({ kind: "io", message: "The disk is full." }),
        ),
    });
    act(() => result.current.install(JEI));
    await waitFor(() => expect(stepOf(result)).toBe("installing"));

    unmount();
    await act(async () => installed.resolve(DONE));

    await waitFor(() =>
      expect(onLostFailure).toHaveBeenCalledWith("The disk is full."),
    );
  });

  test("updates a held project to a chosen file without a plan", async () => {
    const { result, backend } = renderAdding({ content_update: DONE });
    const held = {
      ...JEI,
      installed: { custom: true },
    } as unknown as ContentHit;

    act(() => result.current.installFile(held, SERVED_FILE));
    await waitFor(() =>
      expect(backend.argsOf("content_update")).toHaveLength(1),
    );
    await waitFor(() => expect(stepOf(result)).toBe("idle"));

    expect(backend.argsOf("content_update")).toEqual([
      { instance: "pack", source: "curseforge", fileId: "5101366" },
    ]);
  });
});
