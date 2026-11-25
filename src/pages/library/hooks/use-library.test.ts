import { act, waitFor } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { MainAction } from "@/hooks/use-main-action";
import type { Profile } from "@/lib/auth";
import type { ActiveDownload } from "@/lib/downloads";
import type { PackState } from "@/lib/install";
import type { Instance } from "@/lib/instances";
import { fails, type Commands } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { useLibrary } from "./use-library";

const OPEN: Instance = {
  id: "open",
  name: "Open pack",
  origin: { source: "createrington", slug: "createrington" },
  createdAt: 0,
  project: null,
};

const OTHER: Instance = { ...OPEN, id: "other", name: "Other pack" };

const OUTDATED: PackState = {
  action: "update",
  installed: "1.3.3",
  latest: "1.3.4",
  kept: false,
  behind: true,
  game: {
    minecraftVersion: "1.21.1",
    loader: "neoforge",
    loaderVersion: "21.1.249",
  },
};

const ACTION = {
  game: null,
  summary: "Up to date",
  action: "play",
  busy: false,
  behind: false,
  working: false,
  progress: null,
  refusal: null,
  label: "Play",
  playing: false,
  settled: true,
  checked: true,
} as unknown as MainAction;

const PROFILE = {
  uuid: "player",
  membership: "not-a-member",
  appReachable: true,
} as unknown as Profile;

const UNREADABLE = {
  kind: "disk",
  message: "The instances folder could not be read.",
};

const COPYING = {
  key: "run-copy",
  instance: "copy",
  queued: false,
  progress: { label: "Copying...", done: 1, total: 4 },
} as unknown as ActiveDownload;

function start(commands: Commands, shown = true) {
  const given: { shown: boolean; downloads: ActiveDownload[] } = {
    shown,
    downloads: [],
  };
  const rendered = renderHookWith(
    () => useLibrary(OPEN, ACTION, given.downloads, PROFILE, null, given.shown),
    { game_running: null, game_last_played: {}, ...commands },
  );
  return {
    ...rendered,
    show(next: boolean) {
      given.shown = next;
      rendered.rerender();
    },
    download(next: ActiveDownload[]) {
      given.downloads = next;
      rendered.rerender();
    },
  };
}

describe("useLibrary", () => {
  test("lists the instances with the state of each one that is not open", async () => {
    const { result, backend } = start({
      instances_list: [OPEN, OTHER],
      pack_state: OUTDATED,
    });

    expect(result.current.entries).toBeNull();
    expect(result.current.failed).toBe(false);

    await waitFor(() =>
      expect(result.current.entries?.map((entry) => entry.name)).toEqual([
        "Open pack",
        "Other pack",
      ]),
    );
    await waitFor(() => expect(result.current.entries?.[1].behind).toBe(true));
    expect(backend.argsOf("pack_state")).toEqual([
      expect.objectContaining({ instance: "other" }),
    ]);
    expect(result.current.entries?.[0].label).toBe("Play");
  });

  test("says that the list failed and with what, and asks again on retry", async () => {
    const { result, backend } = start({ instances_list: fails(UNREADABLE) });

    await waitFor(() => expect(result.current.failed).toBe(true));
    expect(result.current.error).toEqual(UNREADABLE);
    expect(result.current.entries).toBeNull();

    backend.answer("instances_list", [OPEN]);
    act(() => result.current.retry());

    expect(result.current.failed).toBe(false);
    await waitFor(() => expect(result.current.entries).toHaveLength(1));
    expect(result.current.error).toBeNull();
  });

  test("keeps the list it holds when asking again fails", async () => {
    const { result, backend } = start({
      instances_list: [OPEN, OTHER],
      pack_state: OUTDATED,
    });
    await waitFor(() => expect(result.current.entries).toHaveLength(2));

    backend.answer("instances_list", fails(UNREADABLE));
    act(() => result.current.refresh());

    await waitFor(() =>
      expect(backend.argsOf("instances_list")).toHaveLength(2),
    );
    await act(() => Promise.resolve());
    expect(result.current.failed).toBe(false);
    expect(result.current.entries).toHaveLength(2);
  });

  test("asks nothing while the library was never shown, and lists once it is", async () => {
    const { result, backend, show } = start(
      { instances_list: [OPEN], pack_state: OUTDATED },
      false,
    );
    await act(() => Promise.resolve());
    expect(backend.argsOf("instances_list")).toHaveLength(0);

    show(true);

    await waitFor(() => expect(result.current.entries).toHaveLength(1));
    expect(backend.argsOf("instances_list")).toHaveLength(1);
  });

  test("lists again when an instance it does not hold starts a run, and shows that run", async () => {
    const { result, backend, download } = start({
      instances_list: [OPEN, OTHER],
      pack_state: OUTDATED,
    });
    await waitFor(() => expect(result.current.entries).toHaveLength(2));
    const copy: Instance = { ...OPEN, id: "copy", name: "Open pack (2)" };
    backend.answer("instances_list", [OPEN, OTHER, copy]);

    download([COPYING]);

    await waitFor(() => expect(result.current.entries).toHaveLength(3));
    expect(backend.argsOf("instances_list")).toHaveLength(2);
    const shown = result.current.entries?.find((entry) => entry.id === "copy");
    expect(shown).toMatchObject({
      name: "Open pack (2)",
      summary: "Installing",
      progress: 25,
      busy: true,
    });

    const asked = () =>
      backend.argsOf("pack_state").map((args) => args.instance);
    expect(asked()).not.toContain("copy");

    download([]);

    await waitFor(() =>
      expect(backend.argsOf("instances_list")).toHaveLength(3),
    );
    await waitFor(() => expect(asked()).toContain("copy"));
  });

  test("drops the state of an earlier list once a newer one is there", async () => {
    const waiting: ((state: PackState) => void)[] = [];
    const { result, backend } = start({
      instances_list: [OPEN, OTHER],
      pack_state: () => new Promise<PackState>((done) => waiting.push(done)),
    });
    await waitFor(() => expect(waiting).toHaveLength(1));

    act(() => result.current.refresh());
    await waitFor(() => expect(waiting).toHaveLength(2));
    await act(async () => waiting[0](OUTDATED));

    expect(result.current.entries?.[1].behind).toBe(false);
    await act(async () => waiting[1]({ ...OUTDATED, behind: false }));
    expect(backend.argsOf("instances_list")).toHaveLength(2);
    expect(result.current.entries?.[1].known).toBe(true);
  });
});
