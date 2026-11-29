import { waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, test, vi } from "vitest";
import { showUpdate } from "@/components/toasts/show";
import type { LauncherUpdate } from "@/hooks/use-launcher-update";
import type { MainAction } from "@/hooks/use-main-action";
import type { Navigation, Page } from "@/hooks/use-navigation";
import type { ReleaseNote } from "@/lib/notes";
import type { OwnedInstanceState } from "@/screens/hooks/use-instance-state";
import { renderHookWith } from "@/test/render";
import { useMainNotices } from "./use-main-notices";

vi.mock("@/components/toasts/show", () => ({
  showFailure: vi.fn(),
  showUpdate: vi.fn(),
}));

const NOTE: ReleaseNote = {
  version: "0.5.5",
  date: "2026-11-20",
  summary: "Imports",
  changes: [],
};

const LAUNCHER: LauncherUpdate = {
  available: null,
  required: false,
  holding: false,
  checking: false,
  install: vi.fn(),
  download: vi.fn(),
  stop: vi.fn(),
  recheck: vi.fn(),
};

const UPDATABLE: Partial<MainAction> = {
  ready: true,
  checked: true,
  action: "update",
  busy: false,
  latest: "1.3.4",
};

interface Setup {
  action?: Partial<MainAction>;
  newest?: Partial<MainAction> | null;
  contentUpdates?: string[];
  page?: Page;
}

function start(setup: Setup = {}) {
  const go = vi.fn();
  const state = {
    instance: { id: "first" },
    modpack: { name: "Createrington" },
    action: { ...UPDATABLE, ...setup.action },
    latest: { current: setup.newest === undefined ? null : setup.newest },
    settings: {
      stored: {
        releaseNotesShown: false,
        finishedNotifications: true,
        updateNotifications: true,
        crashNotifications: true,
        failureNotifications: true,
      },
    },
    updates: {
      byPath: new Map((setup.contentUpdates ?? []).map((path) => [path, {}])),
    },
  } as unknown as OwnedInstanceState;
  const navigation = {
    page: setup.page ?? "overview",
    go,
  } as unknown as Navigation;
  const rendered = renderHookWith(
    () =>
      useMainNotices({
        state,
        update: LAUNCHER,
        navigation,
        onDiagnostics: () => undefined,
      }),
    {
      release_notes: { notes: [NOTE], unseen: false },
      crash_last_take: null,
      settings_set_aside_take: null,
    },
  );
  return { ...rendered, go };
}

function offered(key: string) {
  const notice = vi
    .mocked(showUpdate)
    .mock.calls.map(([shown]) => shown)
    .find((shown) => shown.key === key);
  if (!notice) throw new Error(`No update was offered as ${key}`);
  return notice;
}

beforeEach(() => {
  vi.mocked(showUpdate).mockReset();
});

describe("useMainNotices", () => {
  test("offers the newer release of the modpack once it is checked and nothing runs", () => {
    start();

    expect(offered("pack:first:1.3.4").description).toBe("Createrington 1.3.4");
  });

  test.each<[string, Partial<MainAction>]>([
    ["the state has not been checked with the app", { checked: false }],
    ["the instance is up to date", { action: "play" }],
    ["the instance is busy", { busy: true }],
  ])("offers no modpack update while %s", (_, action) => {
    start({ action });

    expect(showUpdate).not.toHaveBeenCalled();
  });

  test("the offer's button updates through the newest action, if that is still an idle update", () => {
    const idle = { busy: false, action: "update", run: vi.fn() };
    start({ newest: idle as Partial<MainAction> });
    offered("pack:first:1.3.4").action?.onClick();
    expect(idle.run).toHaveBeenCalledTimes(1);

    vi.mocked(showUpdate).mockReset();
    const busy = { busy: true, action: "update", run: vi.fn() };
    start({ newest: busy as Partial<MainAction> });
    offered("pack:first:1.3.4").action?.onClick();
    expect(busy.run).not.toHaveBeenCalled();

    vi.mocked(showUpdate).mockReset();
    const updated = { busy: false, action: "play", run: vi.fn() };
    start({ newest: updated as Partial<MainAction> });
    offered("pack:first:1.3.4").action?.onClick();
    expect(updated.run).not.toHaveBeenCalled();
  });

  test("counts the content with an update and opens the Contents page from the offer", () => {
    const { go } = start({
      action: { action: "play" },
      contentUpdates: ["mods/sodium.jar", "mods/jade.jar"],
    });

    expect(offered("content:first").description).toBe(
      "2 updates for Createrington",
    );
    offered("content:first").action?.onClick();
    expect(go).toHaveBeenCalledWith("contents");
  });

  test("leaves the content offer out on the Contents page", () => {
    start({
      action: { action: "play" },
      contentUpdates: ["mods/sodium.jar"],
      page: "contents",
    });

    expect(showUpdate).not.toHaveBeenCalled();
  });

  test("hands back the release notes of this build", async () => {
    const { result } = start();

    await waitFor(() => expect(result.current.notes).toEqual([NOTE]));
    expect(result.current.open).toBe(false);
  });
});
