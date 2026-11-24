import { screen, waitFor } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import { InstanceContext, type InstanceState } from "@/hooks/use-instance";
import type { PlannedDependency } from "@/lib/contents";
import { DEFAULT_CONTENT } from "@/lib/settings";
import { deferred, type Commands } from "@/test/backend";
import {
  BLOCKED_FILE,
  FILTERS_OFFERED,
  JEI_FOUND,
  JEI_PLAN,
  SERVED_FILE,
} from "@/test/content";
import { renderWith } from "@/test/render";
import { AddContentDialog } from "./AddContentDialog";

const LIBRARY: PlannedDependency = {
  projectId: "419699",
  project: null,
  required: true,
  state: "install",
  file: { ...SERVED_FILE, projectId: "419699", id: "5200001" },
};

const INSTALLED = { installed: ["mods/jei.jar"], skipped: [] };

function renderDialog(commands: Commands, contentLocked = false) {
  const joinContent = vi.fn();
  const reload = vi.fn();
  const state = {
    instance: { id: "pack" },
    curseforge: "app",
    content: DEFAULT_CONTENT,
    contents: { items: [], reload },
    contentActions: {
      track: <T,>(operation: Promise<T>) => operation,
      reportFailure: () => undefined,
    },
    action: { contentLocked, joinContent },
  } as unknown as InstanceState;
  const rendered = renderWith(
    <InstanceContext.Provider value={state}>
      <AddContentDialog
        kind="mod"
        open
        dropped={null}
        dragging={false}
        onClose={() => undefined}
        onOpenSettings={() => undefined}
      />
    </InstanceContext.Provider>,
    {
      content_search: JEI_FOUND,
      content_categories: [],
      content_filters: FILTERS_OFFERED,
      ...commands,
    },
  );
  return { ...rendered, joinContent, reload };
}

function installButton() {
  return screen.findByRole("button", { name: "Install Just Enough Items" });
}

describe("AddContentDialog", () => {
  test("installs a result into the instance that is open", async () => {
    const installed = deferred<typeof INSTALLED>();
    const { user, backend, joinContent } = renderDialog({
      content_plan_newest: JEI_PLAN,
      content_install: () => installed.promise,
    });

    await user.click(await installButton());
    await waitFor(() =>
      expect(backend.argsOf("content_install")).toMatchObject([
        { instance: "pack", fileId: "5101366", chosen: [] },
      ]),
    );
    expect(await screen.findByText("Installing")).toBeTruthy();
    expect(joinContent).toHaveBeenCalledTimes(1);

    installed.resolve(INSTALLED);

    expect(await screen.findByText("Installed")).toBeTruthy();
    expect(backend.argsOf("content_search")[0]).toMatchObject({
      instance: "pack",
      source: "curseforge",
      kind: "mod",
    });
  });

  test("asks what comes along before it installs", async () => {
    const { user, backend } = renderDialog({
      content_plan_newest: { ...JEI_PLAN, dependencies: [LIBRARY] },
      content_install: INSTALLED,
    });

    await user.click(await installButton());

    expect(
      await screen.findByRole("heading", { name: "Install Just Enough Items" }),
    ).toBeTruthy();
    expect(screen.getByText("2 files, 2.4 MB to download")).toBeTruthy();
    expect(backend.argsOf("content_install")).toEqual([]);

    await user.click(screen.getByRole("button", { name: "Install" }));

    await waitFor(() =>
      expect(backend.argsOf("content_install")).toMatchObject([
        { chosen: ["419699"] },
      ]),
    );
    expect(await screen.findByText("Installed")).toBeTruthy();
  });

  test("returns to the results when the player cancels the choices", async () => {
    const { user } = renderDialog({
      content_plan_newest: { ...JEI_PLAN, dependencies: [LIBRARY] },
    });
    await user.click(await installButton());
    await screen.findByRole("heading", { name: "Install Just Enough Items" });

    await user.click(screen.getByRole("button", { name: "Cancel" }));

    expect(await installButton()).toHaveProperty("disabled", false);
  });

  test("explains a file that has to be downloaded by hand", async () => {
    const { user, backend, reload } = renderDialog({
      content_plan_newest: { ...JEI_PLAN, file: BLOCKED_FILE },
    });

    await user.click(await installButton());

    expect(
      await screen.findByRole("heading", {
        name: "Cannot download from CurseForge",
      }),
    ).toBeTruthy();
    expect(backend.argsOf("content_install")).toEqual([]);

    await user.click(screen.getAllByRole("button", { name: "Close" })[0]);

    await waitFor(() => expect(reload).toHaveBeenCalledTimes(1));
  });

  test("holds every row back while another one is planned", async () => {
    const planned = deferred<typeof JEI_PLAN>();
    const { user } = renderDialog({
      content_plan_newest: () => planned.promise,
      content_install: INSTALLED,
    });

    await user.click(await installButton());

    await waitFor(async () =>
      expect(await installButton()).toHaveProperty("disabled", true),
    );
    planned.resolve(JEI_PLAN);
    expect(await screen.findByText("Installed")).toBeTruthy();
  });

  test("installs nothing while the instance's content is locked", async () => {
    renderDialog({}, true);

    expect(await installButton()).toHaveProperty("disabled", true);
  });
});
