import { emit } from "@tauri-apps/api/event";
import { act, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import { InstanceContext, type InstanceState } from "@/hooks/use-instance";
import type { ContentRow, ContentUpdateRow } from "@/lib/contents";
import { DEFAULT_CONTENT } from "@/lib/settings";
import type { ContentActions } from "@/pages/modpack/contents/hooks/use-content-actions";
import type { ContentUpdates } from "@/pages/modpack/contents/hooks/use-content-updates";
import type { Contents } from "@/pages/modpack/contents/hooks/use-contents";
import type { Commands } from "@/test/backend";
import { FILTERS_OFFERED, JEI_FOUND } from "@/test/content";
import { renderWith } from "@/test/render";
import { sizeEveryElement } from "@/test/sized";
import { ContentsPage } from "./ContentsPage";

const BASE: ContentRow = {
  logoUrl: null,
  title: "Sodium",
  version: "0.6.0",
  author: "jellysquid3",
  summary: null,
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

const SODIUM = BASE;

const JEI: ContentRow = {
  ...BASE,
  title: "Just Enough Items",
  version: "19.21.0",
  author: "mezz",
  name: "jei-19.21.0.jar",
  path: "mods/jei-19.21.0.jar",
  origin: {
    origin: "pack",
    fileId: 5101366,
    projectId: 238222,
    source: "curseforge",
  },
};

const NOTES: ContentRow = {
  ...BASE,
  title: "notes",
  version: null,
  author: null,
  folder: "resourcepacks",
  name: "notes.zip",
  path: "resourcepacks/notes.zip",
  origin: { origin: "by-hand" },
};

const NEWER: ContentUpdateRow = {
  source: "modrinth",
  path: SODIUM.path,
  projectId: "AANobbMI",
  installedId: "v060",
  fileId: "v061",
  fileName: "sodium-0.6.1.jar",
  version: "0.6.1",
};

interface Shown {
  contents?: Partial<Contents>;
  updates?: Partial<ContentUpdates>;
  actions?: Partial<ContentActions>;
  managed?: boolean;
  contentLocked?: boolean;
  commands?: Commands;
}

function renderPage(shown: Shown = {}) {
  const handlers = {
    retry: vi.fn(),
    retryUpdates: vi.fn(),
    switchOn: vi.fn(),
    update: vi.fn(),
    askDelete: vi.fn(),
    dismissFailure: vi.fn(),
    onOpenSettings: vi.fn(),
  };
  const contents: Contents = {
    items: [SODIUM, JEI, NOTES],
    twins: new Set(),
    loading: false,
    failed: false,
    error: null,
    stale: false,
    retry: handlers.retry,
    reload: () => undefined,
    ...shown.contents,
  };
  const updates: ContentUpdates = {
    byPath: new Map(),
    failed: false,
    error: null,
    retry: handlers.retryUpdates,
    ...shown.updates,
  };
  const actions: ContentActions = {
    switched: new Map(),
    updating: new Map(),
    removing: new Map(),
    failure: null,
    deletion: null,
    manual: null,
    track: (operation) => operation,
    reportFailure: () => undefined,
    switchOn: handlers.switchOn,
    update: handlers.update,
    askDelete: handlers.askDelete,
    toggleChosen: () => undefined,
    cancelDelete: () => undefined,
    confirmDelete: () => undefined,
    closeManual: () => undefined,
    dismissFailure: handlers.dismissFailure,
    ...shown.actions,
  };
  const action = {
    contentLocked: shown.contentLocked ?? false,
    joinContent: () => undefined,
  };
  const state = {
    instance: { id: "pack" },
    curseforge: "app",
    content: DEFAULT_CONTENT,
    contents,
    contentActions: actions,
    action,
  } as unknown as InstanceState;
  const rendered = renderWith(
    <InstanceContext.Provider value={state}>
      <ContentsPage
        instance="pack"
        contents={contents}
        updates={updates}
        actions={actions}
        action={action}
        managed={shown.managed ?? true}
        notice={<p>A notice</p>}
        onOpenSettings={handlers.onOpenSettings}
      />
    </InstanceContext.Provider>,
    shown.commands,
  );
  return { ...rendered, ...handlers };
}

function rowOf(title: string): HTMLElement {
  const row = screen.getByText(title).closest("tr");
  if (!row) throw new Error(`No row shows ${title}`);
  return row;
}

function tab(name: string): HTMLElement {
  return screen.getByRole("tab", { name: new RegExp(`^${name}`) });
}

async function listening() {
  await act(async () => {
    await new Promise((done) => setTimeout(done, 0));
  });
}

sizeEveryElement(1000, 600);

describe("ContentsPage, the list", () => {
  test("shows what is installed with its version and where it came from", async () => {
    renderPage();
    await listening();

    expect(within(rowOf("Sodium")).getByText("0.6.0")).toBeTruthy();
    expect(within(rowOf("Sodium")).getByText("Custom")).toBeTruthy();
    expect(within(rowOf("Sodium")).getByText("jellysquid3")).toBeTruthy();
    expect(
      within(rowOf("Just Enough Items")).getByText("Modpack"),
    ).toBeTruthy();
    expect(within(rowOf("notes.zip")).getByText("Custom")).toBeTruthy();
    expect(within(tab("All")).getByText("3")).toBeTruthy();
    expect(within(tab("Resource packs")).getByText("1")).toBeTruthy();
    expect(screen.getByText("A notice")).toBeTruthy();
  });

  test("holds the place of the rows and the counts while the contents are being read", async () => {
    renderPage({ contents: { items: [], loading: true } });
    await listening();

    expect(screen.getByRole("table").getAttribute("aria-busy")).toBe("true");
    expect(screen.queryByText("Nothing is installed yet.")).toBeNull();
    expect(tab("All").textContent).toBe("All");
    expect(
      screen.getByRole<HTMLButtonElement>("button", { name: "Add" }).disabled,
    ).toBe(true);
  });

  test("says in the words Rust gave that the contents could not be read, and asks again", async () => {
    const { user, retry } = renderPage({
      contents: {
        items: [],
        failed: true,
        error: { kind: "io", message: "The mods folder is locked." },
      },
    });
    await listening();

    expect(screen.getByRole("alert").textContent).toContain(
      "The mods folder is locked.",
    );

    await user.click(screen.getByRole("button", { name: "Try again" }));

    expect(retry).toHaveBeenCalledTimes(1);
  });

  test("narrows the list to a folder and to what the search matches", async () => {
    const { user } = renderPage();
    await listening();

    await user.click(tab("Resource packs"));
    expect(screen.queryByText("Sodium")).toBeNull();
    expect(screen.getByText("notes.zip")).toBeTruthy();

    await user.click(tab("Shaders"));
    expect(screen.getByText("Nothing matches.")).toBeTruthy();

    await user.click(tab("All"));
    await user.type(
      screen.getByRole("textbox", { name: "Search the contents" }),
      "mezz",
    );
    expect(screen.getByText("Just Enough Items")).toBeTruthy();
    expect(screen.queryByText("Sodium")).toBeNull();
  });

  test("tells an instance with nothing installed from a search without a match", async () => {
    renderPage({ contents: { items: [] } });
    await listening();

    expect(screen.getByText("Nothing is installed yet.")).toBeTruthy();
    expect(screen.queryByText("Nothing matches.")).toBeNull();
  });

  test("keeps the list it held when a refresh failed, and says so", async () => {
    const { user, retry } = renderPage({ contents: { stale: true } });
    await listening();

    const notice = screen.getByRole("status");
    expect(notice.textContent).toContain(
      "The list could not be refreshed and shows what it held before.",
    );
    expect(screen.getByText("Sodium")).toBeTruthy();

    await user.click(within(notice).getByRole("button", { name: "Try again" }));

    expect(retry).toHaveBeenCalledTimes(1);
  });

  test("says why the updates could not be checked and checks again", async () => {
    const { user, retryUpdates, retry } = renderPage({
      updates: {
        failed: true,
        error: { kind: "network", message: "No connection." },
      },
    });
    await listening();

    const notice = screen.getByRole("status");
    expect(notice.textContent).toContain(
      "The updates could not be checked. No connection.",
    );

    await user.click(within(notice).getByRole("button", { name: "Try again" }));

    expect(retryUpdates).toHaveBeenCalledTimes(1);
    expect(retry).not.toHaveBeenCalled();
  });
});

describe("ContentsPage, a row", () => {
  test("switches a file off and asks to delete it", async () => {
    const { user, switchOn, askDelete } = renderPage();
    await listening();

    await user.click(screen.getByRole("switch", { name: "Sodium enabled" }));
    await user.click(screen.getByRole("button", { name: "Delete Sodium" }));

    expect(switchOn).toHaveBeenCalledWith(SODIUM, false);
    expect(askDelete).toHaveBeenCalledWith(SODIUM);
  });

  test("offers the newer version of a file and updates to it", async () => {
    const { user, update } = renderPage({
      updates: { byPath: new Map([[SODIUM.path, NEWER]]) },
    });
    await listening();

    expect(within(rowOf("Sodium")).getByText("0.6.1")).toBeTruthy();

    await user.click(
      screen.getByRole("button", { name: "Actions for Sodium" }),
    );
    await user.click(screen.getByRole("menuitem", { name: "Update to 0.6.1" }));

    expect(update).toHaveBeenCalledWith(SODIUM, NEWER);
  });

  test("shows the switch as the player left it and holds a row that is being updated", async () => {
    renderPage({
      actions: {
        switched: new Map([[JEI.path, false]]),
        updating: new Map([[SODIUM.path, true]]),
      },
    });
    await listening();

    expect(
      screen
        .getByRole("switch", { name: "Just Enough Items enabled" })
        .getAttribute("aria-checked"),
    ).toBe("false");
    expect(within(rowOf("Sodium")).getByText("Updating")).toBeTruthy();
    expect(
      screen.getByRole<HTMLButtonElement>("switch", { name: "Sodium enabled" })
        .disabled,
    ).toBe(true);
  });

  test("blocks every row while the game or an install holds the content", async () => {
    renderPage({ contentLocked: true });
    await listening();

    for (const control of screen.getAllByRole<HTMLButtonElement>("switch")) {
      expect(control.disabled).toBe(true);
    }
    expect(
      screen.getByRole<HTMLButtonElement>("button", { name: "Delete Sodium" })
        .disabled,
    ).toBe(true);
  });

  test("only lists the files of an instance whose content the launcher does not manage", async () => {
    renderPage({ managed: false });
    await listening();

    expect(screen.getByText("Sodium")).toBeTruthy();
    expect(screen.queryByRole("switch")).toBeNull();
    expect(screen.queryByRole("button", { name: "Add" })).toBeNull();
    expect(screen.queryByRole("button", { name: /^Delete / })).toBeNull();
  });

  test("shows the failure of a change in place of the notice until it is dismissed", async () => {
    const { user, dismissFailure } = renderPage({
      actions: { failure: "The file is in use." },
    });
    await listening();

    expect(screen.getByText("The file is in use.")).toBeTruthy();
    expect(screen.queryByText("A notice")).toBeNull();

    await user.click(screen.getByRole("button", { name: "Dismiss" }));

    expect(dismissFailure).toHaveBeenCalledTimes(1);
  });
});

describe("ContentsPage, adding", () => {
  const SEARCH: Commands = {
    content_search: JEI_FOUND,
    content_categories: [],
    content_filters: FILTERS_OFFERED,
  };

  test("searches for the kind of the tab that is open", async () => {
    const { user, backend } = renderPage({ commands: SEARCH });
    await listening();

    await user.click(tab("Shaders"));
    await user.click(screen.getByRole("button", { name: "Add" }));

    expect(await screen.findByRole("dialog")).toBeTruthy();
    await waitFor(() =>
      expect(backend.argsOf("content_search")[0]).toMatchObject({
        instance: "pack",
        kind: "shader",
      }),
    );
  });

  test("offers to take files that are dragged over it", async () => {
    renderPage();
    await listening();
    expect(
      screen.queryByText("Drop to add mods, resource packs or shaders"),
    ).toBeNull();

    await act(() =>
      emit("tauri://drag-enter", {
        paths: ["C:/mods/a.jar"],
        position: { x: 1, y: 1 },
      }),
    );
    expect(
      screen.getByText("Drop to add mods, resource packs or shaders"),
    ).toBeTruthy();

    await act(() => emit("tauri://drag-leave", null));
    expect(
      screen.queryByText("Drop to add mods, resource packs or shaders"),
    ).toBeNull();
  });

  test("takes no dropped files while the launcher does not manage the content", async () => {
    renderPage({ managed: false });
    await listening();

    await act(() =>
      emit("tauri://drag-enter", {
        paths: ["C:/mods/a.jar"],
        position: { x: 1, y: 1 },
      }),
    );

    expect(
      screen.queryByText("Drop to add mods, resource packs or shaders"),
    ).toBeNull();
  });
});
