import { screen, waitFor } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { Membership } from "@/lib/auth";
import type { Instance } from "@/lib/instances";
import type { PackHits } from "@/lib/modpacks";
import type { FeaturedPack } from "@/lib/packs";
import { DEFAULT_CONTENT } from "@/lib/settings";
import { deferred, fails, type Args, type Commands } from "@/test/backend";
import { FILTERS_OFFERED } from "@/test/content";
import { renderWith } from "@/test/render";
import { AddInstanceDialog } from "./AddInstanceDialog";

const CREATERINGTON: FeaturedPack = {
  slug: "createrington",
  name: "Createrington",
  summary: "The server's own modpack",
  iconUrl: null,
  project: null,
  game: {
    minecraftVersion: "1.21.1",
    loader: "neoforge",
    loaderVersion: "21.1.249",
  },
  instance: null,
};

const NO_HITS: PackHits = {
  projects: [],
  pagination: { page: 1, limit: 20, total: 0, totalPages: 0 },
  sort: "relevance",
};

const SEARCH: Commands = {
  pack_search: NO_HITS,
  content_categories: [],
  content_filters: FILTERS_OFFERED,
  minecraft_versions: ["1.21.1", "1.20.1"],
};

interface Setup {
  membership?: Membership;
  featuredFailed?: boolean;
  onInstallPack?: (pack: FeaturedPack) => Promise<void>;
  onCreated?: (instance: Instance) => Promise<void>;
  commands?: Commands;
}

function renderDialog({
  membership = "member",
  featuredFailed = false,
  onInstallPack = () => Promise.resolve(),
  onCreated = () => Promise.resolve(),
  commands = {},
}: Setup = {}) {
  return renderWith(
    <AddInstanceDialog
      open
      featured={featuredFailed ? null : [CREATERINGTON]}
      featuredFailed={featuredFailed}
      membership={membership}
      curseforge="app"
      content={DEFAULT_CONTENT}
      onInstallPack={onInstallPack}
      onCreated={onCreated}
      onImported={() => Promise.resolve()}
      onClose={() => undefined}
      onOpenSettings={() => undefined}
    />,
    { ...SEARCH, ...commands },
  );
}

async function openFeatured(setup: Setup = {}) {
  const rendered = renderDialog(setup);
  await rendered.user.click(screen.getByRole("tab", { name: "Createrington" }));
  return rendered;
}

async function openCustom(setup: Setup = {}) {
  const rendered = renderDialog(setup);
  await rendered.user.click(screen.getByRole("tab", { name: "Custom" }));
  const create = screen.getByRole("button", { name: "Create" });
  return { ...rendered, create };
}

describe("AddInstanceDialog", () => {
  test("opens on Modpacks and switches between the tabs", async () => {
    const { user } = await openFeatured({
      commands: {
        import_scan: ({ launcher }: Args) => ({
          launcher,
          installed: false,
          found: [],
        }),
      },
    });

    expect(
      screen
        .getByRole("tab", { name: "Modpacks" })
        .getAttribute("aria-selected"),
    ).toBe("true");
    expect(
      screen.getByRole("button", { name: "Install Createrington" }),
    ).toBeTruthy();

    await user.click(screen.getByRole("tab", { name: "Custom" }));
    expect(screen.getByRole("textbox", { name: "Name" })).toBeTruthy();

    await user.click(screen.getByRole("tab", { name: "Import" }));
    expect(screen.queryByRole("textbox", { name: "Name" })).toBeNull();
    expect(
      screen.getByRole("navigation", { name: "Import from" }),
    ).toBeTruthy();
  });

  test("tells a player who is not a member to apply", async () => {
    await openFeatured({ membership: "not-a-member" });

    expect(
      screen.getByText("The Createrington modpacks are for members."),
    ).toBeTruthy();
    expect(screen.getByRole("button", { name: "Apply to join" })).toBeTruthy();
    expect(
      screen.queryByRole("button", { name: "Install Createrington" }),
    ).toBeNull();
  });

  test("tells a banned player why the modpacks are gone", async () => {
    await openFeatured({ membership: "banned" });

    expect(
      screen.getByText("This player is banned from Createrington."),
    ).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Apply to join" })).toBeNull();
  });

  test("says so when the featured modpacks cannot be loaded", async () => {
    await openFeatured({ featuredFailed: true });

    expect(
      screen.getByText("The Createrington modpacks cannot be loaded right now"),
    ).toBeTruthy();
  });

  test("shows why a featured modpack could not be installed", async () => {
    const { user } = await openFeatured({
      onInstallPack: () =>
        Promise.reject({ kind: "network", message: "The app is unreachable." }),
    });

    await user.click(
      screen.getByRole("button", { name: "Install Createrington" }),
    );

    expect(await screen.findByText("The app is unreachable.")).toBeTruthy();
  });

  test("keeps Create disabled until the Minecraft versions are in", async () => {
    const versions = deferred<string[]>();
    const { create } = await openCustom({
      commands: { minecraft_versions: () => versions.promise },
    });

    expect(create).toHaveProperty("disabled", true);
    versions.resolve(["1.21.1"]);

    await waitFor(() => expect(create).toHaveProperty("disabled", false));
  });

  test("keeps Create disabled and offers Try again when the versions fail", async () => {
    const { create, user, backend } = await openCustom({
      commands: {
        minecraft_versions: fails({ kind: "network", message: "Offline." }),
      },
    });

    expect(
      await screen.findByText("The versions could not be read."),
    ).toBeTruthy();
    expect(create).toHaveProperty("disabled", true);
    backend.answer("minecraft_versions", ["1.21.1"]);
    await user.click(screen.getByRole("button", { name: "Try again" }));

    await waitFor(() => expect(create).toHaveProperty("disabled", false));
    expect(screen.queryByText("The versions could not be read.")).toBeNull();
  });

  test("hands a created instance on", async () => {
    const onCreated = vi.fn(() => Promise.resolve());
    const survival = { id: "survival", name: "Survival" };
    const { create, user } = await openCustom({
      onCreated,
      commands: { instance_create_custom: survival },
    });
    await waitFor(() => expect(create).toHaveProperty("disabled", false));
    await user.type(screen.getByRole("textbox", { name: "Name" }), "Survival");

    await user.click(create);

    await waitFor(() => expect(onCreated).toHaveBeenCalledWith(survival));
  });

  test("names a failed create and lets the player dismiss it", async () => {
    const onCreated = vi.fn(() => Promise.resolve());
    const { create, user, backend } = await openCustom({
      onCreated,
      commands: {
        instance_create_custom: fails({
          kind: "io",
          message: "The instance folder could not be made.",
        }),
      },
    });
    await waitFor(() => expect(create).toHaveProperty("disabled", false));
    await user.type(screen.getByRole("textbox", { name: "Name" }), "Survival");

    await user.click(create);

    expect(
      await screen.findByText("The instance folder could not be made."),
    ).toBeTruthy();
    expect(backend.argsOf("instance_create_custom")[0]).toMatchObject({
      name: "Survival",
      minecraftVersion: "1.21.1",
    });
    expect(onCreated).not.toHaveBeenCalled();
    await user.click(screen.getByRole("button", { name: "Dismiss" }));
    expect(
      screen.queryByText("The instance folder could not be made."),
    ).toBeNull();
  });
});
