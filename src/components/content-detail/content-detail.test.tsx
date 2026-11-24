import { Dialog } from "@createrington/ui";
import { screen } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type {
  ContentFile,
  DetailProject,
  DetailSource,
  ListedVersions,
  ProjectDetails,
} from "@/lib/contents";
import { DialogContent } from "@/components/ui/dialog";
import { renderWith } from "@/test/render";
import { ContentDetail } from "./content-detail";

const PACK: DetailProject = {
  source: "modrinth",
  id: "cogs",
  kind: "modpack",
  name: "Cogs",
  summary: null,
  author: null,
  iconUrl: null,
  url: "https://modrinth.com/modpack/cogs",
};

function version(id: string): ContentFile {
  return {
    source: "modrinth",
    projectId: "cogs",
    id,
    fileName: `cogs-${id}.mrpack`,
    size: 1,
    sha1: "0".repeat(40),
    pageUrl: "https://modrinth.com/modpack/cogs",
    download: { servedBy: "modrinth", url: "https://cdn.modrinth.com/c" },
    displayName: id,
    version: id,
    releaseType: "release",
    publishedAt: null,
    gameVersions: ["1.21.1"],
    loaders: ["neoforge"],
    dependencies: [],
    downloads: null,
    changelog: null,
  };
}

const LISTED: ListedVersions = {
  files: [version("3.0.0"), version("2.0.0")],
  pagination: { page: 0, limit: 20, total: 2, totalPages: 1 },
  target: { minecraftVersion: null, loader: null },
  installed: null,
  newest: version("2.0.0"),
  unfit: ["3.0.0"],
};

const DETAILS: ProjectDetails = {
  ...PACK,
  url: "https://modrinth.com/modpack/cogs",
  slug: "cogs",
  latestFiles: [],
  description: null,
  downloads: null,
  followers: null,
  categories: [],
  license: null,
  links: { source: null, issues: null, wiki: null, discord: null },
  createdAt: null,
  updatedAt: null,
  gallery: [],
};

const ASKED: DetailSource = {
  details: () => Promise.resolve(DETAILS),
  versions: () => Promise.resolve(LISTED),
};

function renderDetail(asked: DetailSource = ASKED) {
  const onInstall = vi.fn();
  const rendered = renderWith(
    <Dialog open>
      <DialogContent>
        <ContentDetail
          asked={asked}
          project={PACK}
          blocked={false}
          installing={false}
          failure={null}
          refreshKey={null}
          onInstall={onInstall}
          onDismissFailure={() => undefined}
        />
      </DialogContent>
    </Dialog>,
  );
  return { ...rendered, onInstall };
}

describe("ContentDetail", () => {
  test("the main button installs the file the answer names", async () => {
    const { user, onInstall } = renderDetail();

    await user.click(
      await screen.findByRole("button", { name: "Install 2.0.0 of Cogs" }),
    );

    expect(onInstall).toHaveBeenCalledWith(LISTED.newest);
  });

  test("an installed project with nothing newer to offer reads as installed", async () => {
    renderDetail({
      ...ASKED,
      versions: () =>
        Promise.resolve({ ...LISTED, installed: "1.0.0", newest: null }),
    });

    expect(await screen.findByText("Installed")).toBeTruthy();
    expect(screen.queryByText("Not available")).toBeNull();
    expect(screen.queryByRole("button", { name: /^Install / })).toBeNull();
  });

  test("a project with no file to install says so", async () => {
    renderDetail({
      ...ASKED,
      versions: () =>
        Promise.resolve({ ...LISTED, files: [], unfit: [], newest: null }),
    });

    expect(await screen.findByText("Not available")).toBeTruthy();
  });

  test("a version the answer marks as unfit cannot be installed", async () => {
    const { user } = renderDetail();

    await user.click(screen.getByRole("tab", { name: "Versions" }));

    expect(
      await screen.findByRole("button", { name: "Install 2.0.0" }),
    ).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Install 3.0.0" })).toBeNull();
    expect(screen.getByText("Not available")).toBeTruthy();
  });
});
