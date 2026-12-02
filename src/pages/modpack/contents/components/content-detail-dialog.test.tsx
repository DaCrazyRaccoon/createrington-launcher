import { screen, waitFor } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type {
  ContentFile,
  ContentRow,
  ContentVersions,
  ProjectDetails,
} from "@/lib/contents";
import type { Commands } from "@/test/backend";
import { TWIN_FILE } from "@/test/content";
import { renderWith } from "@/test/render";
import { ContentDetailDialog } from "./content-detail-dialog";

const SODIUM: ContentRow = {
  logoUrl: null,
  title: "Sodium",
  version: "0.6.0",
  author: "jellysquid3",
  summary: "A fast renderer",
  iconUrl: null,
  logo: null,
  pageUrl: "https://modrinth.com/mod/sodium",
  folder: "mods",
  kind: "file",
  name: "sodium-0.6.0.jar",
  path: "mods/sodium-0.6.0.jar",
  size: 1_000_000,
  enabled: true,
  origin: {
    origin: "added",
    addedAt: 0,
    source: "modrinth",
    projectId: "AANobbMI",
    versionId: "v060",
  },
};

function fileOf(id: string, version: string): ContentFile {
  return {
    ...TWIN_FILE,
    projectId: "AANobbMI",
    id,
    fileName: `sodium-${version}.jar`,
    displayName: `Sodium ${version}`,
    version,
  };
}

const HELD = fileOf("v060", "0.6.0");
const NEWER = fileOf("v061", "0.6.1");

const VERSIONS: ContentVersions = {
  files: [NEWER, HELD],
  pagination: { page: 0, limit: 20, total: 2, totalPages: 1 },
  target: { minecraftVersion: "1.21.1", loader: "neoforge" },
  installed: "v060",
  newest: NEWER,
};

const DETAILS: ProjectDetails = {
  source: "modrinth",
  id: "AANobbMI",
  kind: "mod",
  name: "Sodium",
  summary: "A fast renderer",
  author: "jellysquid3",
  iconUrl: null,
  url: "https://modrinth.com/mod/sodium",
  slug: "sodium",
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

function renderDialog(
  more: {
    item?: ContentRow | null;
    readOnly?: boolean;
    blocked?: boolean;
  } = {},
  commands: Commands = {},
) {
  const onInstall = vi.fn();
  const onClose = vi.fn();
  const rendered = renderWith(
    <ContentDetailDialog
      instance="pack"
      item={"item" in more ? (more.item ?? null) : SODIUM}
      blocked={more.blocked ?? false}
      readOnly={more.readOnly ?? false}
      installing={false}
      failure={null}
      refreshKey={null}
      onInstall={onInstall}
      onDismissFailure={() => undefined}
      onClose={onClose}
    />,
    { content_details: DETAILS, content_versions: VERSIONS, ...commands },
  );
  return { ...rendered, onInstall, onClose };
}

describe("ContentDetailDialog", () => {
  test("asks the site of the row for its project, as the instance that is open", async () => {
    const { backend } = renderDialog();

    expect(await screen.findByRole("dialog")).toBeTruthy();
    await waitFor(() =>
      expect(backend.argsOf("content_details")).toEqual([
        { instance: "pack", source: "modrinth", projectId: "AANobbMI" },
      ]),
    );
    await waitFor(() =>
      expect(backend.argsOf("content_versions")[0]).toMatchObject({
        instance: "pack",
        source: "modrinth",
        projectId: "AANobbMI",
      }),
    );
    await screen.findByRole("button", { name: "Install 0.6.1 of Sodium" });
  });

  test("hands the row and the newer file to the update", async () => {
    const { user, onInstall } = renderDialog();

    await user.click(
      await screen.findByRole("button", { name: "Install 0.6.1 of Sodium" }),
    );

    expect(onInstall).toHaveBeenCalledWith(SODIUM, NEWER);
  });

  test("only says what is installed for a file that cannot be replaced", async () => {
    renderDialog({ readOnly: true });

    expect(await screen.findByText("Installed 0.6.0")).toBeTruthy();
    expect(screen.queryByRole("button", { name: /^Install / })).toBeNull();
  });

  test("holds the update back while the content is locked", async () => {
    renderDialog({ blocked: true });

    const install = await screen.findByRole<HTMLButtonElement>("button", {
      name: "Install 0.6.1 of Sodium",
    });

    expect(install.disabled).toBe(true);
  });

  test("stays closed and asks nothing without a row", async () => {
    const { backend } = renderDialog({ item: null });

    expect(screen.queryByRole("dialog")).toBeNull();
    expect(backend.argsOf("content_details")).toEqual([]);
  });
});
