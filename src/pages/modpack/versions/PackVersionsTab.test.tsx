import { screen, within } from "@testing-library/react";
import { afterEach, describe, expect, test, vi } from "vitest";
import type { MainAction } from "@/hooks/use-main-action";
import type { PackVersion } from "@/lib/modpacks";
import type { PackVersionList } from "@/pages/modpack/versions/hooks/use-pack-versions";
import { renderWith } from "@/test/render";
import { PackVersionsTab } from "./PackVersionsTab";

const NEWEST = {
  fits: true,
  source: "modrinth",
  projectId: "cogs",
  id: "v9",
  fileName: "cogs-2.1.0.mrpack",
  displayName: "Cogs & Steam 2.1.0",
  version: "2.1.0",
  releaseType: "release",
  publishedAt: null,
  gameVersions: ["1.21.1"],
  loaders: ["neoforge"],
} as unknown as PackVersion;

const OLDER = {
  ...NEWEST,
  id: "v8",
  fileName: "cogs-2.0.0.mrpack",
  displayName: "Cogs & Steam 2.0.0",
  version: "2.0.0",
} as PackVersion;

const LIST: PackVersionList = {
  files: [NEWEST, OLDER],
  held: NEWEST.id,
  newest: NEWEST.id,
  pagination: { page: 1, limit: 20, total: 2, totalPages: 1 },
  page: 0,
  loading: false,
  loadingRows: 0,
  failed: false,
  error: null,
  retryAt: null,
  goTo: () => undefined,
  retry: () => undefined,
};

function fadingDialogs() {
  const styleOf = window.getComputedStyle.bind(window);
  let animation = "fade-in";
  vi.spyOn(window, "getComputedStyle").mockImplementation((element, pseudo) =>
    Object.defineProperty(styleOf(element, pseudo), "animationName", {
      get: () => animation,
      configurable: true,
    }),
  );
  return {
    fadeOut() {
      animation = "fade-out";
    },
  };
}

function renderTab(list: PackVersionList = LIST) {
  const install = vi.fn();
  const action = {
    busy: false,
    installed: "2.1.0",
    install,
    repair: () => undefined,
    update: () => undefined,
  } as unknown as MainAction;
  const rendered = renderWith(
    <PackVersionsTab
      name="Cogs & Steam"
      action={action}
      list={list}
      unavailable={false}
      onOpenSettings={() => undefined}
    />,
  );
  return { ...rendered, install };
}

afterEach(() => {
  vi.restoreAllMocks();
});

describe("PackVersionsTab", () => {
  test("installs an older version once the player confirms", async () => {
    const { user, install } = renderTab();

    await user.click(screen.getByRole("button", { name: "Install" }));
    const alert = screen.getByRole("alertdialog");
    expect(within(alert).getByText("Install 2.0.0?")).toBeTruthy();
    await user.click(within(alert).getByRole("button", { name: "Install" }));

    expect(install).toHaveBeenCalledWith("v8");
  });

  test("keeps the version in the title while the alert fades out", async () => {
    const dialogs = fadingDialogs();
    const { user, install } = renderTab();
    await user.click(screen.getByRole("button", { name: "Install" }));
    const alert = screen.getByRole("alertdialog");

    dialogs.fadeOut();
    await user.click(within(alert).getByRole("button", { name: "Cancel" }));

    expect(alert.getAttribute("data-state")).toBe("closed");
    expect(within(alert).getByText("Install 2.0.0?")).toBeTruthy();
    expect(install).not.toHaveBeenCalled();
  });

  test("offers only the changelog for a version that does not fit the instance", () => {
    const unfit = { ...OLDER, fits: false } as PackVersion;
    renderTab({ ...LIST, files: [NEWEST, unfit] });

    expect(screen.queryByRole("button", { name: "Install" })).toBeNull();
    expect(screen.getAllByRole("button", { name: "Changelog" })).toHaveLength(
      2,
    );
  });

  test("says when a list that failed can be asked for again", () => {
    renderTab({
      ...LIST,
      files: [],
      failed: true,
      retryAt: Date.now() + 90_000,
    });

    expect(screen.getByText("The versions could not be loaded.")).toBeTruthy();
    expect(
      screen.getByRole("button", { name: "Try again in 2 min" }),
    ).toBeTruthy();
  });

  test("tells a failed list in the words Rust gave", () => {
    renderTab({
      ...LIST,
      files: [],
      failed: true,
      error: { kind: "rate-limited", message: "CurseForge is busy." },
    });

    expect(screen.getByRole("alert").textContent).toContain(
      "CurseForge is busy.",
    );
    expect(screen.queryByText("The versions could not be loaded.")).toBeNull();
  });
});
