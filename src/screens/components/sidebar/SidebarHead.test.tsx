import { screen, within } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { MainAction } from "@/hooks/use-main-action";
import type { Modpack } from "@/lib/modpack";
import type { Library, LibraryEntry } from "@/pages/library/hooks/use-library";
import { renderWith } from "@/test/render";
import { SidebarHead } from "./SidebarHead";

const MODPACK: Modpack = {
  name: "Cogs & Steam",
  icon: "",
  fallbackIcon: "",
  picture: "",
  lightPicture: "",
  wordmark: "",
  branded: false,
};

function entry(id: string, name: string, more: Partial<LibraryEntry> = {}) {
  return {
    id,
    name,
    modpack: { ...MODPACK, name },
    about: null,
    game: "NeoForge 1.21.1",
    lastPlayed: null,
    summary: "Up to date",
    tone: "ready",
    progress: null,
    action: "play",
    refusal: null,
    behind: false,
    label: "Play",
    busy: false,
    playing: false,
    known: true,
    ...more,
  } satisfies LibraryEntry;
}

const COGS = entry("cogs", "Cogs & Steam");
const SKY = entry("sky", "Skyblock", {
  game: null,
  summary: "Installing",
  tone: "busy",
  progress: 40,
});
const MANY = [
  COGS,
  SKY,
  ...["Alpha", "Beta", "Gamma", "Delta", "Epsilon"].map((name) =>
    entry(name.toLowerCase(), name),
  ),
];

interface Setup {
  entries?: LibraryEntry[] | null;
  inLibrary?: boolean;
  collapsed?: boolean;
  summary?: string;
}

function renderHead({
  entries = [COGS, SKY],
  inLibrary = false,
  collapsed = false,
  summary = "Up to date",
}: Setup = {}) {
  const refresh = vi.fn();
  const onOpenInstance = vi.fn();
  const onOpenLibrary = vi.fn();
  const library: Library = {
    entries,
    featured: [],
    featuredFailed: false,
    failed: false,
    error: null,
    playing: null,
    retry: () => undefined,
    refresh,
  };
  const action = {
    action: "play",
    busy: false,
    behind: false,
    summary,
  } as MainAction;
  const rendered = renderWith(
    <SidebarHead
      collapsed={collapsed}
      instance="cogs"
      inLibrary={inLibrary}
      modpack={MODPACK}
      action={action}
      library={library}
      onOpenInstance={onOpenInstance}
      onOpenLibrary={onOpenLibrary}
    />,
  );
  return { ...rendered, refresh, onOpenInstance, onOpenLibrary };
}

function head(): HTMLElement {
  return screen.getAllByRole("button")[0];
}

async function opened(setup: ReturnType<typeof renderHead>) {
  await setup.user.click(head());
  return screen.getByRole("dialog", { name: "Instances" });
}

describe("SidebarHead", () => {
  test("names the open instance with what its main action says", () => {
    renderHead();

    expect(head().textContent).toBe("Cogs & SteamUp to date");
  });

  test("names the Library and counts its instances while the Library is open", () => {
    renderHead({ inLibrary: true });

    expect(head().textContent).toBe("Library2 instances");
  });

  test("is named for a screen reader when it is collapsed to its picture", () => {
    renderHead({ collapsed: true });

    expect(screen.getByRole("button", { name: "Cogs & Steam" })).toBeTruthy();
    expect(screen.queryByText("Up to date")).toBeNull();
  });
});

describe("SidebarHead, the menu of instances", () => {
  test("reads the library again each time it opens", async () => {
    const setup = renderHead();
    expect(setup.refresh).not.toHaveBeenCalled();

    await opened(setup);

    expect(setup.refresh).toHaveBeenCalledOnce();
  });

  test("lists each instance with its game and state and marks the open one", async () => {
    const menu = await opened(renderHead());

    const rows = within(menu).getAllByRole("listitem");
    expect(rows.map((row) => row.textContent)).toEqual([
      "Cogs & SteamNeoForge 1.21.1 · Up to date",
      "SkyblockInstalling 40%",
    ]);
    expect(
      within(rows[0]).getByRole("button").getAttribute("aria-current"),
    ).toBe("true");
    expect(
      within(rows[1]).getByRole("button").hasAttribute("aria-current"),
    ).toBe(false);
  });

  test("marks no instance while the Library is open", async () => {
    const menu = await opened(renderHead({ inLibrary: true }));

    const current = within(menu)
      .getAllByRole("button")
      .filter((row) => row.hasAttribute("aria-current"));
    expect(current).toHaveLength(0);
  });

  test("opens the picked instance and closes", async () => {
    const setup = renderHead();
    const menu = await opened(setup);

    await setup.user.click(
      within(menu).getByRole("button", { name: /Skyblock/ }),
    );

    expect(setup.onOpenInstance).toHaveBeenCalledExactlyOnceWith("sky");
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  test("goes to the Library and closes", async () => {
    const setup = renderHead();
    const menu = await opened(setup);

    await setup.user.click(
      within(menu).getByRole("button", { name: /Open library/ }),
    );

    expect(setup.onOpenLibrary).toHaveBeenCalledOnce();
    expect(setup.onOpenInstance).not.toHaveBeenCalled();
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  test("has no search for a handful of instances", async () => {
    const menu = await opened(renderHead());

    expect(within(menu).queryByRole("textbox")).toBeNull();
  });

  test("searches by name once there are more than six, and forgets the search when it closes", async () => {
    const setup = renderHead({ entries: MANY });
    const menu = await opened(setup);
    const search = within(menu).getByRole("textbox", {
      name: "Search the instances",
    });
    expect(document.activeElement).toBe(search);

    await setup.user.type(search, "sky");
    expect(
      within(menu)
        .getAllByRole("listitem")
        .map((row) => row.textContent),
    ).toEqual(["SkyblockInstalling 40%"]);

    await setup.user.clear(search);
    await setup.user.type(search, "zzz");
    expect(within(menu).getByText("No instance matches")).toBeTruthy();

    await setup.user.keyboard("{Escape}");
    const again = await opened(setup);

    expect(within(again).getAllByRole("listitem")).toHaveLength(MANY.length);
  });
});
