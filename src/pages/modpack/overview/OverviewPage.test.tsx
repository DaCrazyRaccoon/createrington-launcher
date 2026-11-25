import { act, screen, waitFor } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { MainAction } from "@/hooks/use-main-action";
import type { Playtime } from "@/lib/game";
import type { Modpack } from "@/lib/modpack";
import { fails, type Backend, type Commands } from "@/test/backend";
import { renderWith } from "@/test/render";
import { OverviewPage } from "./OverviewPage";

const MODPACK: Modpack = {
  name: "Createrington",
  icon: "icon.png",
  fallbackIcon: "fallback.png",
  picture: "",
  lightPicture: "",
  wordmark: "",
  branded: false,
};

const PLAYED: Playtime = { lastPlayedAt: 1_600_000_000, playedSeconds: 5400 };

const PROGRESS = {
  label: "Downloading...",
  done: 50_000_000,
  total: 200_000_000,
  filesDone: 3,
  filesTotal: 12,
};

function renderPage(action: Partial<MainAction> = {}, commands: Commands = {}) {
  const cancel = vi.fn();
  const rendered = renderWith(
    <OverviewPage
      instance="pack"
      modpack={MODPACK}
      action={
        {
          action: "play",
          busy: false,
          behind: false,
          playing: false,
          working: false,
          cancellable: false,
          installed: "1.7.0",
          latest: "1.8.0",
          summary: "Update available",
          progress: null,
          game: {
            minecraftVersion: "1.21.1",
            loader: "neoforge",
            loaderVersion: "21.1.249",
          },
          cancel,
          ...action,
        } as MainAction
      }
      notice={<p>A notice</p>}
    />,
    { game_playtime: PLAYED, ...commands },
  );
  return { ...rendered, cancel };
}

function factOf(label: string): string | null {
  const term = screen.queryByText(label, { selector: "dt" });
  return term?.nextElementSibling?.textContent ?? null;
}

async function playtimeRead(backend: Backend) {
  await waitFor(() => expect(backend.argsOf("game_playtime")).toHaveLength(1));
  await act(async () => undefined);
}

describe("OverviewPage", () => {
  test("names the instance, its game and the version that is installed", async () => {
    renderPage();

    expect(screen.getByRole("heading", { name: "Createrington" })).toBeTruthy();
    expect(
      screen.getByText("NeoForge 21.1.249 · Minecraft 1.21.1"),
    ).toBeTruthy();
    expect(factOf("Version")).toBe("1.7.0Update available");
    expect(screen.getByText("A notice")).toBeTruthy();
    expect(await screen.findByText("Played")).toBeTruthy();
  });

  test("shows the newest version until one is installed, and none when neither is known", async () => {
    const first = renderPage({ installed: null, summary: "Not installed" });
    expect(factOf("Version")).toBe("1.8.0Not installed");
    await screen.findByText("Played");
    first.unmount();

    renderPage({ installed: null, latest: null });
    await screen.findByText("Played");
    expect(factOf("Version")).toBeNull();
  });

  test("says how long the instance was played once Rust has answered", async () => {
    const { backend } = renderPage();

    expect(factOf("Played")).toBeNull();
    expect(await screen.findByText("1.5 hours")).toBeTruthy();
    expect(factOf("Last played")).not.toBeNull();
    expect(backend.argsOf("game_playtime")).toEqual([{ instance: "pack" }]);
  });

  test("leaves out the time played of an instance that was started but never played", async () => {
    renderPage(
      {},
      { game_playtime: { lastPlayedAt: 1_600_000_000, playedSeconds: 0 } },
    );

    await screen.findByText("Last played");

    expect(factOf("Played")).toBeNull();
  });

  test("leaves out both facts of an instance that was never started", async () => {
    const { backend } = renderPage(
      {},
      { game_playtime: { lastPlayedAt: null, playedSeconds: 0 } },
    );

    await playtimeRead(backend);

    expect(factOf("Last played")).toBeNull();
    expect(factOf("Played")).toBeNull();
    expect(factOf("Version")).not.toBeNull();
  });

  test("shows no playtime and no failure when it could not be read", async () => {
    const { backend } = renderPage(
      {},
      { game_playtime: fails({ kind: "io", message: "Unreadable." }) },
    );

    await playtimeRead(backend);

    expect(factOf("Played")).toBeNull();
    expect(screen.queryByRole("alert")).toBeNull();
  });
});

describe("OverviewPage, the progress bar", () => {
  test("shows what an install has done and lets the player cancel it", async () => {
    const { user, cancel } = renderPage({
      working: true,
      cancellable: true,
      progress: PROGRESS,
    });

    expect(screen.getByText("Downloading...")).toBeTruthy();
    expect(screen.getByText("3 of 12 files · 50 of 200 MB")).toBeTruthy();
    expect(screen.getByRole("progressbar")).toBeTruthy();

    await user.click(screen.getByRole("button", { name: "Cancel" }));

    expect(cancel).toHaveBeenCalledTimes(1);
    await screen.findByText("Played");
  });

  test("offers no Cancel for work that cannot be cancelled", async () => {
    renderPage({ working: true, cancellable: false, progress: PROGRESS });

    expect(screen.getByRole("progressbar")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Cancel" })).toBeNull();
    await screen.findByText("Played");
  });

  test("stays away while nothing is being installed", async () => {
    renderPage({ working: false, progress: PROGRESS });

    expect(screen.queryByRole("progressbar")).toBeNull();
    expect(screen.queryByText("Downloading...")).toBeNull();
    await screen.findByText("Played");
  });
});
