import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import { showFailure, showSaved, showUpdate } from "@/components/toasts/show";
import type { LauncherUpdate } from "@/hooks/use-launcher-update";
import { setWantedNotices, wantsNotice } from "@/lib/notices";
import type { LauncherValues } from "@/lib/settings";
import type { AvailableUpdate } from "@/lib/update";
import { renderHookWith } from "@/test/render";
import { useUpdateNotices } from "./use-update-notices";

vi.mock("@/components/toasts/show", () => ({
  showFailure: vi.fn(),
  showSaved: vi.fn(),
  showUpdate: vi.fn(),
}));

type Input = Parameters<typeof useUpdateNotices>[0];

const STORED = {
  finishedNotifications: true,
  updateNotifications: true,
  crashNotifications: true,
  failureNotifications: true,
} as unknown as LauncherValues;

const OFFERED: AvailableUpdate = {
  version: "0.5.1",
  manual: false,
  state: { status: "offered" },
};

function launcher(more: Partial<LauncherUpdate> = {}): LauncherUpdate {
  return {
    available: null,
    required: false,
    holding: false,
    checking: false,
    install: vi.fn(),
    download: vi.fn(),
    stop: vi.fn(),
    recheck: vi.fn(),
    ...more,
  };
}

function start(more: Partial<Input> = {}) {
  const input: Input = {
    stored: STORED,
    launcher: launcher(),
    instance: "first",
    modpack: "Createrington",
    packUpdate: null,
    contentUpdates: 0,
    onContents: false,
    onUpdatePack: vi.fn(),
    onOpenContents: vi.fn(),
    ...more,
  };
  const { rerender } = renderHookWith(() => useUpdateNotices({ ...input }));
  return {
    input,
    show: (next: Partial<Input>) => {
      Object.assign(input, next);
      rerender();
    },
  };
}

function shownUpdates() {
  return vi.mocked(showUpdate).mock.calls.map(([notice]) => notice);
}

beforeEach(() => {
  vi.mocked(showFailure).mockReset();
  vi.mocked(showSaved).mockReset();
  vi.mocked(showUpdate).mockReset();
});

afterEach(() => {
  setWantedNotices({
    finished: true,
    update: true,
    crash: true,
    failure: true,
  });
});

describe("useUpdateNotices, the launcher", () => {
  test("offers a newer launcher with a button that installs it", () => {
    const { show } = start({ launcher: launcher({ available: OFFERED }) });

    expect(shownUpdates()).toEqual([
      expect.objectContaining({
        key: "launcher:0.5.1",
        title: "Launcher update available",
        description: "Version 0.5.1",
        sentence: "Version 0.5.1 of the launcher is available.",
      }),
    ]);
    expect(shownUpdates()[0].action?.label).toBe("Update");

    const newest = launcher({ available: OFFERED });
    show({ launcher: newest });
    shownUpdates()[0].action?.onClick();

    expect(newest.install).toHaveBeenCalledTimes(1);
    expect(showUpdate).toHaveBeenCalledTimes(1);
  });

  test("names the button Download for an update the player installs by hand", () => {
    start({
      launcher: launcher({ available: { ...OFFERED, manual: true } }),
    });

    expect(shownUpdates()[0].action?.label).toBe("Download");
  });

  test("offers no launcher update before the settings are read, while the start is held or when the update is required", () => {
    const { show } = start({
      stored: null,
      launcher: launcher({ available: OFFERED }),
    });
    expect(showUpdate).not.toHaveBeenCalled();

    show({
      stored: STORED,
      launcher: launcher({ available: OFFERED, holding: true }),
    });
    show({ launcher: launcher({ available: OFFERED, required: true }) });
    expect(showUpdate).not.toHaveBeenCalled();

    show({ launcher: launcher({ available: OFFERED }) });
    expect(showUpdate).toHaveBeenCalledTimes(1);
  });

  test("says why an update could not be installed, with the download as the way out", () => {
    const failed = launcher({
      available: {
        ...OFFERED,
        state: {
          status: "failed",
          error: "No space left.",
          downloadHelps: true,
        },
      },
    });
    start({ launcher: failed });

    expect(showFailure).toHaveBeenCalledWith("No space left.", {
      label: "Download",
      onClick: expect.any(Function),
    });
    vi.mocked(showFailure).mock.calls[0][1]?.onClick();
    expect(failed.download).toHaveBeenCalledTimes(1);
    expect(showUpdate).not.toHaveBeenCalled();
  });

  test("offers no download of an update that failed its safety check", () => {
    const unsafe = launcher({
      available: {
        ...OFFERED,
        state: { status: "failed", error: "Not safe.", downloadHelps: false },
      },
    });
    start({ launcher: unsafe });

    expect(showFailure).toHaveBeenCalledWith("Not safe.", undefined);
  });

  test("says where a downloaded update is, once", () => {
    const saved = launcher({
      available: {
        ...OFFERED,
        state: { status: "saved", folder: "/home/player/Downloads" },
      },
    });
    const { show } = start({ launcher: saved });
    show({ launcher: { ...saved } });

    expect(showSaved).toHaveBeenCalledTimes(1);
    expect(showSaved).toHaveBeenCalledWith(
      "Launcher update downloaded",
      "The installer is in /home/player/Downloads. Run it to update.",
    );
    expect(showFailure).not.toHaveBeenCalled();
  });
});

describe("useUpdateNotices, the modpack and its content", () => {
  test("offers a newer release of the modpack with a button that updates it", () => {
    const { input } = start({ packUpdate: "1.3.4" });

    expect(shownUpdates()).toEqual([
      expect.objectContaining({
        key: "pack:first:1.3.4",
        title: "Modpack update available",
        description: "Createrington 1.3.4",
        sentence: "Createrington 1.3.4 is available.",
      }),
    ]);

    shownUpdates()[0].action?.onClick();
    expect(input.onUpdatePack).toHaveBeenCalledTimes(1);
  });

  test("holds the modpack and content offers back until the settings are read and the start is over", () => {
    const { show } = start({
      stored: null,
      packUpdate: "1.3.4",
      contentUpdates: 2,
    });
    expect(showUpdate).not.toHaveBeenCalled();

    show({ stored: STORED, launcher: launcher({ holding: true }) });
    expect(showUpdate).not.toHaveBeenCalled();

    show({ launcher: launcher() });
    expect(shownUpdates().map((notice) => notice.key)).toEqual([
      "pack:first:1.3.4",
      "content:first",
    ]);
  });

  test("counts the content updates and opens the Contents page from the offer", () => {
    const { input } = start({ contentUpdates: 2 });

    expect(shownUpdates()).toEqual([
      expect.objectContaining({
        key: "content:first",
        description: "2 updates for Createrington",
        sentence: "Createrington has 2 updates for its content.",
      }),
    ]);
    expect(shownUpdates()[0].action?.label).toBe("View");

    shownUpdates()[0].action?.onClick();
    expect(input.onOpenContents).toHaveBeenCalledTimes(1);
  });

  test("writes one update in the singular", () => {
    start({ contentUpdates: 1 });

    expect(shownUpdates()[0].description).toBe("1 update for Createrington");
  });

  test("leaves the content offer out while the Contents page is open, and when nothing has an update", () => {
    const { show } = start({ contentUpdates: 2, onContents: true });
    expect(showUpdate).not.toHaveBeenCalled();

    show({ contentUpdates: 0, onContents: false });
    expect(showUpdate).not.toHaveBeenCalled();
  });
});

describe("useUpdateNotices, the wanted notices", () => {
  test("tells the toasts which notices the player turned off", () => {
    start({
      stored: { ...STORED, updateNotifications: false } as LauncherValues,
    });

    expect(wantsNotice("update")).toBe(false);
    expect(wantsNotice("crash")).toBe(true);
  });
});
