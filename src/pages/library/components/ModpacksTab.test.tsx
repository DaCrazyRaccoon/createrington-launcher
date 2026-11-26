import { screen, waitFor, within } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { Instance } from "@/lib/instances";
import type { PackHit, PackHits } from "@/lib/modpacks";
import {
  DEFAULT_CONTENT,
  type ContentPreferences,
  type ContentSite,
} from "@/lib/settings";
import { useAddInstance } from "@/pages/library/hooks/use-add-instance";
import { deferred, fails, type Commands } from "@/test/backend";
import { FILTERS_OFFERED, SERVED_FILE } from "@/test/content";
import { renderWith } from "@/test/render";
import { ModpacksTab } from "./ModpacksTab";

const COGS: PackHit = {
  instance: null,
  downloads: 1200,
  source: "modrinth",
  id: "cogs",
  slug: "cogs-and-steam",
  kind: "modpack",
  name: "Cogs & Steam",
  summary: "Trains and factories",
  author: "simibubi",
  iconUrl: null,
  url: "https://modrinth.com/modpack/cogs-and-steam",
};

const SKYBLOCK: PackHit = {
  ...COGS,
  id: "sky",
  slug: "skyblock",
  name: "Skyblock",
  summary: "One island",
  author: null,
};

const OWNED: PackHit = {
  ...COGS,
  id: "fo",
  slug: "fabulously-optimized",
  name: "Fabulously Optimized",
  summary: null,
  author: null,
  instance: "fabulously-optimized",
};

const HITS: PackHits = {
  projects: [COGS, SKYBLOCK, OWNED],
  pagination: { page: 0, limit: 20, total: 45, totalPages: 3 },
  sort: "relevance",
};

const ADDED: Instance = {
  id: "cogs-and-steam",
  name: "Cogs & Steam",
  origin: { source: "modrinth", projectId: "cogs", versionId: "v9" },
  createdAt: 0,
  project: null,
};

interface Setup {
  content?: ContentPreferences;
  blocked?: ContentSite | null;
  commands?: Commands;
}

function renderTab({
  content = DEFAULT_CONTENT,
  blocked = null,
  commands = {},
}: Setup = {}) {
  const onCreated = vi.fn(() => Promise.resolve());
  const onOpen = vi.fn();
  const onOpenSettings = vi.fn();
  function Shown() {
    const add = useAddInstance(onCreated, "modrinth", blocked);
    return (
      <ModpacksTab
        add={add}
        content={content}
        featured={[]}
        featuredFailed={false}
        membership="member"
        noCurseforge={blocked === "curseforge"}
        creating={null}
        failed={null}
        onInstallPack={() => undefined}
        onOpen={onOpen}
        onOpenSettings={onOpenSettings}
      />
    );
  }
  const rendered = renderWith(<Shown />, {
    pack_search: HITS,
    minecraft_versions: ["1.21.1"],
    content_categories: [],
    content_filters: FILTERS_OFFERED,
    pack_newest: { ...SERVED_FILE, source: "modrinth", id: "v9" },
    ...commands,
  });
  return { ...rendered, onCreated, onOpen, onOpenSettings };
}

async function rowOf(name: string): Promise<HTMLElement> {
  return screen.findByRole("button", { name: `Open the detail of ${name}` });
}

function siteTabs(): string[] {
  const list = screen.queryByRole("tablist", { name: "Site" });
  if (!list) return [];
  return within(list)
    .getAllByRole("tab")
    .map((tab) => tab.textContent ?? "");
}

describe("ModpacksTab", () => {
  test("lists what the site found, with Install for a modpack and its place for one in the library", async () => {
    renderTab();

    const cogs = within(await rowOf("Cogs & Steam"));
    expect(cogs.getByText("simibubi")).toBeTruthy();
    expect(cogs.getByText("Trains and factories")).toBeTruthy();
    expect(cogs.getByText("1.2K")).toBeTruthy();
    expect(
      cogs.getByRole("button", { name: "Install Cogs & Steam" }),
    ).toBeTruthy();
    const owned = within(await rowOf("Fabulously Optimized"));
    expect(owned.getByText("In library")).toBeTruthy();
    expect(owned.queryByRole("button")).toBeNull();
  });

  test("opens the detail from the row, but not from its Install button", async () => {
    const { user, onOpen } = renderTab({
      commands: { instance_add_pack_version: ADDED },
    });
    const cogs = await rowOf("Cogs & Steam");

    await user.click(
      within(cogs).getByRole("button", { name: "Install Cogs & Steam" }),
    );
    expect(onOpen).not.toHaveBeenCalled();

    await user.click(within(cogs).getByText("Trains and factories"));
    expect(onOpen).toHaveBeenCalledWith(COGS);
  });

  test("shows which modpack is installing, holds the other installs back, and hands the instance on", async () => {
    const added = deferred<Instance>();
    const { user, onCreated } = renderTab({
      commands: { instance_add_pack_version: () => added.promise },
    });
    const cogs = within(await rowOf("Cogs & Steam"));

    await user.click(
      cogs.getByRole("button", { name: "Install Cogs & Steam" }),
    );

    expect(cogs.getByText("Installing")).toBeTruthy();
    expect(cogs.queryByRole("button")).toBeNull();
    expect(
      screen.getByRole("button", { name: "Install Skyblock" }),
    ).toHaveProperty("disabled", true);

    added.resolve(ADDED);

    await waitFor(() => expect(onCreated).toHaveBeenCalledWith(ADDED));
    await waitFor(() =>
      expect(
        screen.getByRole("button", { name: "Install Skyblock" }),
      ).toHaveProperty("disabled", false),
    );
    expect(
      cogs.getByRole("button", { name: "Install Cogs & Steam" }),
    ).toBeTruthy();
  });

  test("says on its own row why a modpack could not be installed", async () => {
    const { user } = renderTab({
      commands: {
        pack_newest: fails({
          kind: "content-site",
          message: "Modrinth lists no version for this game.",
        }),
      },
    });
    const cogs = within(await rowOf("Cogs & Steam"));

    await user.click(
      cogs.getByRole("button", { name: "Install Cogs & Steam" }),
    );

    expect(
      await cogs.findByText("Modrinth lists no version for this game."),
    ).toBeTruthy();
    expect(cogs.queryByText("Trains and factories")).toBeNull();
    expect(
      within(await rowOf("Skyblock")).getByText("One island"),
    ).toBeTruthy();
  });

  test("asks the site for the next page and has no page before the first", async () => {
    const { user, backend } = renderTab();
    await rowOf("Cogs & Steam");

    expect(screen.getByRole("button", { name: "Previous" })).toHaveProperty(
      "disabled",
      true,
    );
    await user.click(screen.getByRole("button", { name: "Next" }));

    await waitFor(() =>
      expect(backend.argsOf("pack_search").map((call) => call.page)).toEqual([
        0, 1,
      ]),
    );
  });

  test("offers the sites the settings show, and no choice when only one is left", () => {
    const all = renderTab();
    expect(siteTabs()).toEqual(["CurseForge", "Modrinth", "Createrington"]);
    all.unmount();

    const own = renderTab({
      content: { ...DEFAULT_CONTENT, sites: ["modrinth"] },
    });
    expect(siteTabs()).toEqual(["Modrinth", "Createrington"]);
    own.unmount();

    renderTab({
      content: {
        sites: ["modrinth"],
        createrington: false,
        defaultSite: "modrinth",
      },
    });
    expect(siteTabs()).toEqual([]);
    expect(
      screen.getByRole("textbox", { name: "Search the modpacks on Modrinth" }),
    ).toBeTruthy();
  });

  test("searches nothing on CurseForge while it is not available, and leads to Settings", async () => {
    const { user, backend, onOpenSettings } = renderTab({
      blocked: "curseforge",
    });
    await rowOf("Cogs & Steam");

    await user.click(screen.getByRole("tab", { name: "CurseForge" }));

    expect(screen.getByRole("alert").textContent).toContain(
      "CurseForge is not available",
    );
    expect(
      screen.getByRole("textbox", {
        name: "Search the modpacks on CurseForge",
      }),
    ).toHaveProperty("disabled", true);
    expect(screen.queryByText("Cogs & Steam")).toBeNull();

    await user.click(screen.getByRole("button", { name: "Open Settings" }));

    expect(onOpenSettings).toHaveBeenCalledTimes(1);
    expect(
      backend.argsOf("pack_search").map((call) => call.source),
    ).not.toContain("curseforge");
  });
});
