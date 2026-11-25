import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import { InstanceContext, type InstanceState } from "@/hooks/use-instance";
import type { Modpack } from "@/lib/modpack";
import { DEFAULT_CONTENT } from "@/lib/settings";
import type { Library, LibraryEntry } from "@/pages/library/hooks/use-library";
import { renderWith } from "@/test/render";
import { LibraryPage } from "./LibraryPage";

const MODPACK: Modpack = {
  name: "Createrington",
  icon: "",
  fallbackIcon: "",
  picture: "",
  lightPicture: "",
  wordmark: "",
  branded: false,
};

const PLAYED: LibraryEntry = {
  id: "createrington",
  name: "Createrington",
  modpack: MODPACK,
  about: null,
  game: "NeoForge 1.21.1",
  lastPlayed: 1_792_764_922,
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
};

const HAS_TO_APPLY: LibraryEntry = {
  ...PLAYED,
  refusal: "apply",
  label: "Apply to join",
};

function openMenu() {
  const names = screen.getAllByText("Createrington");
  fireEvent.contextMenu(names[names.length - 1]);
}

function renderPage(entry: LibraryEntry, more: Partial<Library> = {}) {
  const onRun = vi.fn();
  const library: Library = {
    entries: [entry],
    featured: [],
    featuredFailed: false,
    failed: false,
    error: null,
    playing: null,
    retry: () => undefined,
    refresh: () => undefined,
    ...more,
  };
  const state = {
    library,
    profile: { membership: "not-a-member" },
    curseforge: "app",
    content: DEFAULT_CONTENT,
  } as unknown as InstanceState;
  const rendered = renderWith(
    <InstanceContext.Provider value={state}>
      <LibraryPage
        notice={null}
        onOpen={() => undefined}
        onRun={onRun}
        onStop={() => undefined}
        onInstallPack={() => Promise.resolve()}
        onCreated={() => Promise.resolve()}
        onImported={() => Promise.resolve()}
        onOpenSettings={() => undefined}
      />
    </InstanceContext.Provider>,
    { apply_open: null },
  );
  return { ...rendered, onRun };
}

describe("LibraryPage, the list", () => {
  test("shows the instances once they are read", () => {
    renderPage(PLAYED);

    const shelf = screen.getByRole("region", { name: "Installed" });
    expect(shelf.getAttribute("aria-busy")).toBe("false");
    expect(
      within(shelf).getByRole("button", { name: "Open Createrington" }),
    ).toBeTruthy();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  test("holds the place of the instances while they are being read", () => {
    renderPage(PLAYED, { entries: null });

    const shelf = screen.getByRole("region", { name: "Installed" });
    expect(shelf.getAttribute("aria-busy")).toBe("true");
    expect(within(shelf).queryByRole("button")).toBeNull();
    expect(screen.queryByText("The library is empty")).toBeNull();
  });

  test("says in the words Rust gave that the instances could not be read, and asks again", async () => {
    const retry = vi.fn();
    const { user } = renderPage(PLAYED, {
      entries: null,
      failed: true,
      error: { kind: "disk", message: "The instances folder is locked." },
      retry,
    });

    expect(screen.getByRole("alert").textContent).toContain(
      "The instances folder is locked.",
    );
    expect(screen.queryByRole("region", { name: "Installed" })).toBeNull();

    await user.click(screen.getByRole("button", { name: "Try again" }));

    expect(retry).toHaveBeenCalledTimes(1);
  });

  test("says so in its own words when the failure is not one Rust named", () => {
    renderPage(PLAYED, { entries: null, failed: true, error: new Error("x") });

    expect(screen.getByRole("alert").textContent).toContain(
      "The library could not be read.",
    );
  });
});

describe("LibraryPage, the Continue banner", () => {
  test("runs the instance that was played last", async () => {
    const { user, onRun } = renderPage(PLAYED);

    await user.click(screen.getByRole("button", { name: "Play" }));

    expect(onRun).toHaveBeenCalledWith("createrington");
  });

  test("offers to duplicate an instance from its menu, and not while it is busy", async () => {
    const { user, backend, unmount } = renderPage(PLAYED);
    backend.answer("instance_duplicate_offer", {
      name: "Createrington (2)",
      worldsSize: 0,
    });

    openMenu();
    await user.click(
      await screen.findByRole("menuitem", { name: "Duplicate" }),
    );

    expect(await screen.findByText("Duplicate Createrington")).toBeTruthy();
    await waitFor(() =>
      expect(backend.argsOf("instance_duplicate_offer")).toEqual([
        { instance: "createrington" },
      ]),
    );
    unmount();

    renderPage({ ...PLAYED, busy: true, playing: true });
    openMenu();
    const item = await screen.findByRole("menuitem", { name: "Duplicate" });
    expect(item.getAttribute("aria-disabled")).toBe("true");
  });

  test("opens the apply page for a player who has to apply", async () => {
    const { user, backend, onRun } = renderPage(HAS_TO_APPLY);

    await user.click(screen.getByRole("button", { name: "Apply to join" }));

    await waitFor(() => expect(backend.argsOf("apply_open")).toHaveLength(1));
    expect(onRun).not.toHaveBeenCalled();
  });

  test("opens the apply page from the instance's tile as well", async () => {
    const { user, backend, onRun } = renderPage(HAS_TO_APPLY);

    await user.click(
      screen.getByRole("button", { name: "Apply to join Createrington" }),
    );

    await waitFor(() => expect(backend.argsOf("apply_open")).toHaveLength(1));
    expect(onRun).not.toHaveBeenCalled();
  });
});
