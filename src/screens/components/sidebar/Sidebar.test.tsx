import { screen } from "@testing-library/react";
import { afterEach, describe, expect, test, vi } from "vitest";
import { InstanceContext, type InstanceState } from "@/hooks/use-instance";
import type { LauncherUpdate } from "@/hooks/use-launcher-update";
import type { Navigation } from "@/hooks/use-navigation";
import { renderWith } from "@/test/render";
import { Sidebar } from "./Sidebar";

const NO_UPDATE = { available: null } as unknown as LauncherUpdate;

const TOOLTIP_WAIT_MS = 300;

interface Setup {
  collapsed?: boolean;
  contentUpdates?: number;
  behind?: boolean;
  inLibrary?: boolean;
}

function renderSidebar({
  collapsed = false,
  contentUpdates = 0,
  behind = false,
  inLibrary = false,
}: Setup) {
  const go = vi.fn();
  const navigation = {
    page: inLibrary ? "library" : "overview",
    inLibrary,
    go,
  } as unknown as Navigation;
  localStorage.setItem("sidebar-collapsed", String(collapsed));
  const updates = new Map(
    Array.from({ length: contentUpdates }, (_, at) => [`mods/${at}.jar`, {}]),
  );
  const state = {
    instance: { id: "first" },
    modpack: { name: "Cogs & Steam", icon: "", fallbackIcon: "" },
    action: {
      action: "play",
      label: "Play",
      summary: "Up to date",
      behind,
      busy: false,
      playing: false,
      working: false,
      backingUp: false,
      refusal: null,
      progress: null,
    },
    library: { entries: [], playing: null, refresh: () => undefined },
    session: { accounts: [] },
    profile: { name: "Steve", uuid: "0", skinUrl: null },
    downloads: { active: [] },
    updates: { byPath: updates },
    hidden: [],
  } as unknown as InstanceState;
  const { user } = renderWith(
    <InstanceContext.Provider value={state}>
      <Sidebar
        navigation={navigation}
        update={NO_UPDATE}
        version={null}
        onRun={() => undefined}
        onOpenInstance={() => undefined}
        onStop={() => undefined}
        onSignOut={() => undefined}
        onOpenSettings={() => undefined}
      />
    </InstanceContext.Provider>,
  );
  async function tooltipOf(name: RegExp): Promise<string | null> {
    await user.hover(screen.getByRole("button", { name }));
    const shown = await screen
      .findByRole("tooltip", undefined, { timeout: TOOLTIP_WAIT_MS })
      .catch(() => null);
    return shown?.textContent ?? null;
  }
  return { tooltipOf, user, go };
}

afterEach(() => {
  localStorage.clear();
});

describe("Sidebar, the tooltip of a section", () => {
  test("is its name on a collapsed sidebar", async () => {
    const { tooltipOf } = renderSidebar({ collapsed: true });

    expect(await tooltipOf(/^Saves/)).toBe("Saves");
  });

  test("stays the name for Contents with updates on a collapsed sidebar", async () => {
    const { tooltipOf } = renderSidebar({ collapsed: true, contentUpdates: 3 });

    expect(await tooltipOf(/^Contents/)).toBe("Contents");
  });

  test("does not show for Contents with updates on an open sidebar", async () => {
    const { tooltipOf } = renderSidebar({ contentUpdates: 3 });

    expect(await tooltipOf(/^Contents/)).toBeNull();
  });

  test("still tells a screen reader how many updates Contents has", () => {
    renderSidebar({ contentUpdates: 3 });

    expect(
      screen.getByRole("button", { name: "Contents: 3 updates available" }),
    ).toBeTruthy();
  });

  test("stays the name for Versions with a newer version on a collapsed sidebar", async () => {
    const { tooltipOf } = renderSidebar({ collapsed: true, behind: true });

    expect(await tooltipOf(/^Versions/)).toBe("Versions");
  });

  test("does not show for Versions with a newer version on an open sidebar", async () => {
    const { tooltipOf } = renderSidebar({ behind: true });

    expect(await tooltipOf(/^Versions/)).toBeNull();
  });

  test("still tells a screen reader that Versions has a newer one", () => {
    renderSidebar({ behind: true });

    expect(
      screen.getByRole("button", { name: "Versions: Update available" }),
    ).toBeTruthy();
  });
});

describe("the Skins entry of the sidebar", () => {
  test("opens the skins from the sidebar of the library", async () => {
    const { user, go } = renderSidebar({ inLibrary: true });

    await user.click(screen.getByRole("button", { name: "Skins" }));

    expect(go).toHaveBeenCalledExactlyOnceWith("skins");
  });

  test("is not in the sidebar of an instance", () => {
    renderSidebar({ inLibrary: false });

    expect(screen.queryByRole("button", { name: "Skins" })).toBeNull();
    expect(screen.getByRole("button", { name: "Servers" })).toBeTruthy();
  });
});
