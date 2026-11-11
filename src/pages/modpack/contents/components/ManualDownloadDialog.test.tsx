import { screen, waitFor } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { ContentFile, ContentPlan } from "@/lib/contents";
import { renderWith } from "@/test/render";
import { ManualDownloadDialog } from "./ManualDownloadDialog";

const BLOCKED: ContentFile = {
  source: "curseforge",
  projectId: "238222",
  id: "5101366",
  fileName: "jei-1.21.1-neoforge-19.21.0.247.jar",
  size: 1_200_000,
  sha1: "a".repeat(40),
  pageUrl: "https://www.curseforge.com/minecraft/mc-mods/jei/files/5101366",
  download: { servedBy: "manual", url: null },
  displayName: "jei-1.21.1-neoforge-19.21.0.247.jar",
  version: "19.21.0.247",
  releaseType: "release",
  publishedAt: null,
  gameVersions: ["1.21.1"],
  loaders: ["neoforge"],
  dependencies: [],
  downloads: null,
  changelog: null,
};

const TWIN: ContentFile = {
  ...BLOCKED,
  source: "modrinth",
  projectId: "u6dRKJwZ",
  id: "8DKvKj0A",
  pageUrl: "https://modrinth.com/mod/jei/version/8DKvKj0A",
  download: { servedBy: "modrinth", url: "https://cdn.modrinth.com/jei.jar" },
};

const PLAN: ContentPlan = {
  file: BLOCKED,
  project: {
    source: "curseforge",
    id: "238222",
    slug: "jei",
    kind: "mod",
    name: "Just Enough Items",
    summary: null,
    author: null,
    iconUrl: null,
    url: "https://www.curseforge.com/minecraft/mc-mods/jei",
  },
  folder: "mods",
  replaces: null,
  dependencies: [],
  elsewhere: null,
};

function renderDialog(
  plan: ContentPlan,
  onInstallElsewhere?: (file: ContentFile) => void,
  blocked = false,
) {
  return renderWith(
    <ManualDownloadDialog
      instance="pack"
      plan={plan}
      blocked={blocked}
      onInstallElsewhere={onInstallElsewhere}
      onClose={() => undefined}
    />,
    { link_open: null, content_folder_open: null },
  );
}

describe("ManualDownloadDialog", () => {
  test("installs the same file from Modrinth when Modrinth has it", async () => {
    const onInstallElsewhere = vi.fn();
    const { user } = renderDialog(
      { ...PLAN, elsewhere: TWIN },
      onInstallElsewhere,
    );

    expect(
      screen.getByText("The same file is available on Modrinth."),
    ).toBeTruthy();
    await user.click(
      screen.getByRole("button", { name: "Install from Modrinth" }),
    );

    expect(onInstallElsewhere).toHaveBeenCalledWith(TWIN);
  });

  test("holds the offer back while another install runs", () => {
    renderDialog({ ...PLAN, elsewhere: TWIN }, vi.fn(), true);

    const button = screen.getByRole("button", {
      name: "Install from Modrinth",
    });
    expect(button).toHaveProperty("disabled", true);
  });

  test("offers only the manual steps when Modrinth does not have the file", () => {
    renderDialog(PLAN, vi.fn());

    expect(screen.queryByRole("button", { name: /Install from/ })).toBeNull();
    expect(screen.queryByText("Or download it manually:")).toBeNull();
    expect(
      screen.getByRole("heading", { name: "Cannot download from CurseForge" }),
    ).toBeTruthy();
  });

  test("leaves the offer out where nothing can install it", () => {
    renderDialog({ ...PLAN, elsewhere: TWIN });

    expect(screen.queryByRole("button", { name: /Install from/ })).toBeNull();
  });

  test("opens the file's page and the instance's folder", async () => {
    const { user, backend } = renderDialog({
      ...PLAN,
      replaces: "mods/jei-1.21.1-neoforge-19.20.0.241.jar",
    });

    expect(
      screen.getByText("jei-1.21.1-neoforge-19.20.0.241.jar"),
    ).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "Open page" }));
    await user.click(screen.getByRole("button", { name: "Open folder" }));

    await waitFor(() =>
      expect(backend.argsOf("content_folder_open")).toEqual([
        { instance: "pack", folder: "mods" },
      ]),
    );
    expect(backend.argsOf("link_open")).toEqual([{ url: BLOCKED.pageUrl }]);
  });
});
