import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, test, vi } from "vitest";
import { showSaved, showShortcutMade } from "@/components/toasts/show";
import { InstanceContext, type InstanceState } from "@/hooks/use-instance";
import type { Instance } from "@/lib/instances";
import type { ServerRow, ServerStatus } from "@/lib/servers";
import type { Servers } from "@/pages/servers/hooks/use-servers";
import { renderWith } from "@/test/render";
import { ServersPage } from "./servers-page";

vi.mock("@/components/toasts/show", () => ({
  showFailure: vi.fn(),
  showSaved: vi.fn(),
  showShortcutMade: vi.fn(),
}));

const CHECKING: ServerStatus = {
  state: "unknown",
  online: 0,
  max: 0,
  players: [],
  favicon: null,
  motd: [],
  checkedAt: null,
};

const ONLINE: ServerStatus = {
  ...CHECKING,
  state: "online",
  online: 3,
  max: 20,
};
const OFFLINE: ServerStatus = { ...CHECKING, state: "offline" };

const MAIN: Instance = {
  id: "createrington",
  name: "Createrington",
  origin: { source: "createrington", slug: "createrington" },
  createdAt: 0,
  project: null,
};

const TEST: Instance = {
  id: "test-pack",
  name: "Test pack",
  origin: { source: "custom", minecraftVersion: "1.21.1", loader: null },
  createdAt: 0,
  project: null,
};

const SURVIVAL: ServerRow = {
  key: "play.createrington.com",
  name: "Survival",
  address: "play.createrington.com",
  icon: null,
  instances: ["createrington"],
  starred: false,
  status: ONLINE,
};

const CREATIVE: ServerRow = {
  key: "creative.example:25566",
  name: "Creative",
  address: "creative.example:25566",
  icon: null,
  instances: ["createrington", "test-pack"],
  starred: true,
  status: OFFLINE,
};

const LOBBY: ServerRow = {
  key: "lobby.example",
  name: "Lobby",
  address: "lobby.example",
  icon: null,
  instances: ["test-pack"],
  starred: false,
  status: CHECKING,
};

const NAMES = [SURVIVAL, CREATIVE, LOBBY].map((row) => row.name);

interface Setup {
  servers?: Partial<Servers>;
  playing?: boolean;
  busy?: boolean;
  shortcut?: unknown;
}

function renderPage({
  servers = {},
  playing = false,
  busy = false,
  shortcut = "Survival.lnk",
}: Setup = {}) {
  const onJoin = vi.fn();
  const listed: Servers = {
    rows: [SURVIVAL, CREATIVE, LOBBY],
    instances: [MAIN, TEST],
    failed: false,
    error: null,
    refreshing: false,
    retry: vi.fn(),
    refresh: vi.fn(),
    star: vi.fn(),
    ...servers,
  };
  const state = {
    servers: listed,
    action: { playing, busy },
  } as unknown as InstanceState;
  const rendered = renderWith(
    <InstanceContext.Provider value={state}>
      <ServersPage notice={null} onJoin={onJoin} />
    </InstanceContext.Provider>,
    { shortcut_create: shortcut },
  );
  return { ...rendered, onJoin, servers: listed };
}

function rowOf(name: string): HTMLElement {
  const row = screen
    .getAllByRole("listitem")
    .find((item) => within(item).queryByText(name) !== null);
  if (!row) throw new Error(`no row of ${name}`);
  return row;
}

function shownNames(): string[] {
  return screen
    .queryAllByRole("listitem")
    .map((item) => NAMES.find((name) => within(item).queryByText(name)) ?? "");
}

function countOf(tab: string): string | null {
  const label = screen.getByRole("tab", { name: new RegExp(`^${tab}`) });
  return label.textContent?.replace(tab, "") ?? null;
}

beforeEach(() => {
  vi.mocked(showSaved).mockReset();
  vi.mocked(showShortcutMade).mockReset();
});

describe("ServersPage, the list", () => {
  test("lists the servers with the starred one first, each with how it is", () => {
    renderPage();

    expect(shownNames()).toEqual(["Creative", "Survival", "Lobby"]);
    expect(within(rowOf("Survival")).getByText("Online")).toBeTruthy();
    expect(within(rowOf("Survival")).getByText("3/20")).toBeTruthy();
    expect(within(rowOf("Survival")).getByText("Createrington")).toBeTruthy();
    expect(within(rowOf("Creative")).getByText("Offline")).toBeTruthy();
    expect(within(rowOf("Creative")).getByText("Test pack")).toBeTruthy();
    expect(within(rowOf("Lobby")).getByText("Checking")).toBeTruthy();
    expect(within(rowOf("Lobby")).getByText("lobby.example")).toBeTruthy();
  });

  test("counts the servers of each tab and shows only those of the open one", async () => {
    const { user } = renderPage();
    expect(countOf("All")).toBe("3");
    expect(countOf("Starred")).toBe("1");
    expect(countOf("Online")).toBe("1");
    expect(countOf("Offline")).toBe("1");

    await user.click(screen.getByRole("tab", { name: /^Online/ }));
    expect(shownNames()).toEqual(["Survival"]);

    await user.click(screen.getByRole("tab", { name: /^Starred/ }));
    expect(shownNames()).toEqual(["Creative"]);
  });

  test("narrows the servers by name or address, and says when nothing matches", async () => {
    const { user } = renderPage();
    const search = screen.getByRole("textbox", { name: "Search the servers" });

    await user.type(search, "25566");
    expect(shownNames()).toEqual(["Creative"]);

    await user.clear(search);
    await user.type(search, "skyblock");
    expect(shownNames()).toEqual([]);
    expect(screen.getByText("No results")).toBeTruthy();
  });

  test("holds the place of the servers while they are read, without counts", () => {
    renderPage({ servers: { rows: null } });

    expect(shownNames()).toEqual([]);
    expect(countOf("All")).toBe("");
    expect(screen.queryByText("No servers yet")).toBeNull();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  test("says how a server gets here when there is none", () => {
    renderPage({ servers: { rows: [] } });

    expect(screen.getByText("No servers yet")).toBeTruthy();
    expect(countOf("All")).toBe("0");
  });

  test("says in the words Rust gave that the servers could not be read, and asks again", async () => {
    const { user, servers } = renderPage({
      servers: {
        rows: null,
        failed: true,
        error: { kind: "io", message: "servers.dat is damaged." },
      },
    });

    expect(screen.getByRole("alert").textContent).toContain(
      "servers.dat is damaged.",
    );

    await user.click(screen.getByRole("button", { name: "Try again" }));

    expect(servers.retry).toHaveBeenCalledTimes(1);
  });

  test("stars the server of the row and refreshes them all from the header", async () => {
    const { user, servers } = renderPage();

    await user.click(screen.getByRole("button", { name: "Star Survival" }));
    await user.click(screen.getByRole("button", { name: "Unstar Creative" }));
    await user.click(
      screen.getByRole("button", { name: "Refresh the servers" }),
    );

    expect(servers.star).toHaveBeenNthCalledWith(1, SURVIVAL.key);
    expect(servers.star).toHaveBeenNthCalledWith(2, CREATIVE.key);
    expect(servers.refresh).toHaveBeenCalledTimes(1);
  });
});

describe("ServersPage, joining", () => {
  test("joins a server of one instance at once", async () => {
    const { user, onJoin } = renderPage();

    await user.click(
      within(rowOf("Survival")).getByRole("button", { name: "Join" }),
    );

    expect(onJoin).toHaveBeenCalledWith("createrington", SURVIVAL.key);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  test("asks which instance to start for a server that is in several", async () => {
    const { user, onJoin } = renderPage();

    await user.click(
      within(rowOf("Creative")).getByRole("button", { name: "Join" }),
    );
    const dialog = screen.getByRole("dialog", { name: "Join Creative" });
    expect(onJoin).not.toHaveBeenCalled();

    await user.click(within(dialog).getByRole("button", { name: "Test pack" }));

    expect(onJoin).toHaveBeenCalledWith("test-pack", CREATIVE.key);
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  });

  test("joins nothing while the game is running or the launcher is busy", async () => {
    const playing = renderPage({ playing: true });
    const join = within(rowOf("Survival")).getByRole("button", {
      name: "Join",
    });
    expect(join.getAttribute("aria-disabled")).toBe("true");
    await playing.user.click(join);
    expect(playing.onJoin).not.toHaveBeenCalled();
    playing.unmount();

    const busy = renderPage({ busy: true });
    await busy.user.click(
      within(rowOf("Survival")).getByRole("button", { name: "Join" }),
    );
    expect(busy.onJoin).not.toHaveBeenCalled();
  });
});

describe("ServersPage, the menu of a row", () => {
  async function openMenu(setup: Setup, name: string) {
    const rendered = renderPage(setup);
    fireEvent.contextMenu(rowOf(name));
    const menu = await screen.findByRole("menu");
    return { ...rendered, menu };
  }

  test("makes a shortcut that starts the instance on the server", async () => {
    const { user, backend, menu } = await openMenu({}, "Survival");

    await user.click(
      within(menu).getByRole("menuitem", { name: "Create shortcut" }),
    );

    await waitFor(() =>
      expect(showShortcutMade).toHaveBeenCalledWith("Survival.lnk"),
    );
    expect(backend.argsOf("shortcut_create")).toEqual([
      {
        instance: "createrington",
        name: "Survival",
        server: SURVIVAL.key,
        world: null,
      },
    ]);
  });

  test("asks which instance the shortcut starts for a server that is in several", async () => {
    const { user, backend, onJoin, menu } = await openMenu({}, "Creative");

    await user.click(
      within(menu).getByRole("menuitem", { name: "Create shortcut" }),
    );
    const dialog = await screen.findByRole("dialog", {
      name: "Create shortcut to Creative",
    });
    await user.click(within(dialog).getByRole("button", { name: "Test pack" }));

    await waitFor(() =>
      expect(backend.argsOf("shortcut_create")).toEqual([
        {
          instance: "test-pack",
          name: "Creative",
          server: CREATIVE.key,
          world: null,
        },
      ]),
    );
    expect(onJoin).not.toHaveBeenCalled();
  });

  test("copies the address of the server", async () => {
    const { user, menu } = await openMenu({}, "Creative");

    await user.click(
      within(menu).getByRole("menuitem", { name: "Copy address" }),
    );

    await waitFor(() =>
      expect(showSaved).toHaveBeenCalledWith("Address copied", CREATIVE.key),
    );
    expect(await navigator.clipboard.readText()).toBe(CREATIVE.key);
  });

  test("joins from the menu, but not while the game is running", async () => {
    const idle = await openMenu({}, "Survival");
    await idle.user.click(
      within(idle.menu).getByRole("menuitem", { name: "Join" }),
    );
    expect(idle.onJoin).toHaveBeenCalledWith("createrington", SURVIVAL.key);
    idle.unmount();

    const playing = await openMenu({ playing: true }, "Survival");
    const join = within(playing.menu).getByRole("menuitem", { name: "Join" });

    expect(join.getAttribute("aria-disabled")).toBe("true");
  });
});
