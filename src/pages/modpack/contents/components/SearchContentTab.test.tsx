import { screen, waitFor, within } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import { InstanceContext, type InstanceState } from "@/hooks/use-instance";
import type { ContentHit, ContentHits } from "@/lib/contents";
import type { CurseforgeAccess } from "@/lib/curseforge";
import { DEFAULT_CONTENT, type ContentPreferences } from "@/lib/settings";
import type { Commands } from "@/test/backend";
import { FILTERS_OFFERED, JEI, JEI_FOUND } from "@/test/content";
import { renderWith } from "@/test/render";
import { AddContentDialog } from "./AddContentDialog";

const JADE: ContentHit = { ...JEI, id: "324717", slug: "jade", name: "Jade" };

function found(...projects: ContentHit[]): ContentHits {
  return {
    ...JEI_FOUND,
    projects,
    pagination: { ...JEI_FOUND.pagination, total: projects.length },
  };
}

function renderSearch(
  commands: Commands = {},
  curseforge: CurseforgeAccess = "app",
  content: ContentPreferences = DEFAULT_CONTENT,
) {
  const onOpenSettings = vi.fn();
  const state = {
    instance: { id: "pack" },
    curseforge,
    content,
    contents: { items: [], reload: () => undefined },
    contentActions: {
      track: <T,>(operation: Promise<T>) => operation,
      reportFailure: () => undefined,
    },
    action: { contentLocked: false, joinContent: () => undefined },
  } as unknown as InstanceState;
  const rendered = renderWith(
    <InstanceContext.Provider value={state}>
      <AddContentDialog
        kind="shader"
        open
        dropped={null}
        dragging={false}
        onClose={() => undefined}
        onOpenSettings={onOpenSettings}
      />
    </InstanceContext.Provider>,
    {
      content_search: JEI_FOUND,
      content_categories: [],
      content_filters: FILTERS_OFFERED,
      ...commands,
    },
  );
  return { ...rendered, onOpenSettings };
}

function rowOf(name: string): HTMLElement {
  return screen.getByRole("button", {
    name: `Open the detail of ${name}`,
  });
}

describe("SearchContentTab", () => {
  test("searches the kind and the site it names in its search field", async () => {
    const { backend } = renderSearch();

    expect(
      screen.getByRole("textbox", { name: "Search the shaders on CurseForge" }),
    ).toBeTruthy();
    await screen.findByText("Just Enough Items");
    expect(backend.argsOf("content_search")[0]).toMatchObject({
      source: "curseforge",
      kind: "shader",
    });
    expect(screen.getByText("For Minecraft 1.21.1 and NeoForge")).toBeTruthy();
  });

  test("says of a result whether the player or the modpack already holds it", async () => {
    renderSearch({
      content_search: found(
        { ...JEI, installed: { path: "mods/jei.jar", custom: false } },
        { ...JADE, installed: { path: "mods/jade.jar", custom: true } },
      ),
    });

    await screen.findByText("Jade");

    expect(
      within(rowOf("Just Enough Items")).getByText("In modpack"),
    ).toBeTruthy();
    expect(within(rowOf("Jade")).getByText("Installed")).toBeTruthy();
    expect(screen.queryByRole("button", { name: /^Install / })).toBeNull();
  });

  test("offers the other site and searches it when the player switches", async () => {
    const { user, backend } = renderSearch();
    await screen.findByText("Just Enough Items");

    await user.click(screen.getByRole("tab", { name: "Modrinth" }));

    await waitFor(() =>
      expect(backend.argsOf("content_search")).toContainEqual(
        expect.objectContaining({ source: "modrinth", kind: "shader" }),
      ),
    );
    expect(
      screen.getByRole("textbox", { name: "Search the shaders on Modrinth" }),
    ).toBeTruthy();
  });

  test("shows no choice of site when the player keeps only one", async () => {
    renderSearch({}, "app", { ...DEFAULT_CONTENT, sites: ["curseforge"] });

    await screen.findByText("Just Enough Items");

    expect(screen.queryByRole("tablist", { name: "Site" })).toBeNull();
  });

  test("starts on Modrinth without a way to ask CurseForge, and leads to Settings from CurseForge", async () => {
    const { user, backend, onOpenSettings } = renderSearch({}, "none");
    await screen.findByText("Just Enough Items");
    expect(backend.argsOf("content_search")[0]).toMatchObject({
      source: "modrinth",
    });

    await user.click(screen.getByRole("tab", { name: "CurseForge" }));

    expect(screen.getByText("CurseForge is not available")).toBeTruthy();
    expect(
      screen.getByRole<HTMLInputElement>("textbox", {
        name: "Search the shaders on CurseForge",
      }).disabled,
    ).toBe(true);
    expect(screen.queryByText("Just Enough Items")).toBeNull();

    await user.click(screen.getByRole("button", { name: "Open Settings" }));

    expect(onOpenSettings).toHaveBeenCalledTimes(1);
  });

  test("says that nothing matches a search without results", async () => {
    renderSearch({ content_search: found() });

    expect(await screen.findByText("Nothing matches.")).toBeTruthy();
  });
});
