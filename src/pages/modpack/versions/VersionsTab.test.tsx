import { screen, within } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { MainAction } from "@/hooks/use-main-action";
import type { PackRelease } from "@/lib/releases";
import type { Releases } from "@/pages/modpack/versions/hooks/use-releases";
import { renderWith } from "@/test/render";
import { VersionsTab } from "./VersionsTab";

function releaseOf(version: string, notes: string | null = null): PackRelease {
  return {
    version,
    releasedAt: "2026-11-08T10:00:00Z",
    minecraftVersion: "1.21.1",
    modLoader: { name: "neoforge", version: "21.1.249" },
    changelog: {
      previousVersion: null,
      added: [],
      updated: [],
      removed: [],
      notes,
    },
  } as PackRelease;
}

const NOTES =
  "## Fixed\n- a **crash** on start\n- the map\n\nMore on https://createrington.com/news";

const LIST: Releases = {
  releases: [releaseOf("1.8.0", NOTES), releaseOf("1.7.0"), releaseOf("1.6.0")],
  pagination: { page: 1, limit: 10, total: 3, totalPages: 1 },
  page: 0,
  loading: false,
  loadingRows: 0,
  failed: false,
  error: null,
  retryAt: null,
  goTo: () => undefined,
  retry: () => undefined,
};

function renderTab(list: Releases = LIST) {
  const action = {
    action: "play",
    busy: false,
    installed: "1.7.0",
    latest: "1.8.0",
    install: vi.fn(),
    repair: vi.fn(),
    update: vi.fn(),
    run: vi.fn(),
  };
  const rendered = renderWith(
    <VersionsTab action={action as unknown as MainAction} list={list} />,
  );
  return { ...rendered, action };
}

function rowOf(version: string): HTMLElement {
  const row = screen.getByText(version).closest("tr");
  if (!row) throw new Error(`No row shows ${version}`);
  return row;
}

describe("VersionsTab", () => {
  test("offers Repair on the installed version, Update on the newest and Install on an older one", async () => {
    const { user, action } = renderTab();

    expect(within(rowOf("1.7.0")).getByText("Installed")).toBeTruthy();
    expect(within(rowOf("1.8.0")).getByText("Latest")).toBeTruthy();

    await user.click(
      within(rowOf("1.7.0")).getByRole("button", { name: "Repair" }),
    );
    await user.click(
      within(rowOf("1.8.0")).getByRole("button", { name: "Update" }),
    );

    expect(action.repair).toHaveBeenCalledTimes(1);
    expect(action.update).toHaveBeenCalledTimes(1);
    expect(action.run).not.toHaveBeenCalled();
    expect(
      within(rowOf("1.6.0")).getByRole("button", { name: "Install" }),
    ).toBeTruthy();
  });

  test("installs an older version once the player confirms", async () => {
    const { user, action } = renderTab();

    await user.click(
      within(rowOf("1.6.0")).getByRole("button", { name: "Install" }),
    );
    const alert = screen.getByRole("alertdialog");
    expect(within(alert).getByText("Install 1.6.0?")).toBeTruthy();
    expect(
      within(alert).getByText(/The launcher keeps 1\.6\.0 until/),
    ).toBeTruthy();
    expect(action.install).not.toHaveBeenCalled();
    await user.click(within(alert).getByRole("button", { name: "Install" }));

    expect(action.install).toHaveBeenCalledWith("1.6.0");
  });

  test("shows the notes of a release with their heading, list and link", async () => {
    const { user } = renderTab();

    await user.click(
      within(rowOf("1.8.0")).getByRole("button", { name: "Changelog" }),
    );
    const dialog = screen.getByRole("dialog");

    expect(within(dialog).getByText("Version 1.8.0")).toBeTruthy();
    expect(within(dialog).getByText("Fixed")).toBeTruthy();
    expect(within(dialog).queryByText(/##/)).toBeNull();
    expect(within(dialog).getAllByRole("listitem")).toHaveLength(2);
    expect(within(dialog).getByText("crash").tagName).toBe("STRONG");
    expect(
      within(dialog).getByRole("button", {
        name: "https://createrington.com/news",
      }),
    ).toBeTruthy();
  });

  test("says that no version can be installed yet", () => {
    renderTab({ ...LIST, releases: [], pagination: null });

    expect(
      screen.getByText("No version of this modpack can be installed yet."),
    ).toBeTruthy();
  });
});
