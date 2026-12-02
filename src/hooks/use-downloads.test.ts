import { emit } from "@tauri-apps/api/event";
import { act, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, test, vi } from "vitest";
import { showFailure } from "@/components/toasts/show";
import type { MainAction } from "@/hooks/use-main-action";
import { installContent } from "@/lib/contents";
import type {
  DownloadEntry,
  DownloadItem,
  RunningDownload,
} from "@/lib/downloads";
import { labelOnly } from "@/lib/main-action";
import { deferred, fails, type Commands } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { useDownloads } from "./use-downloads";

vi.mock("@/components/toasts/show", () => ({ showFailure: vi.fn() }));

type Installed = Awaited<ReturnType<typeof installContent>>;

const SODIUM: DownloadItem = {
  kind: "mod",
  action: "install",
  name: "Sodium",
  file: "sodium.jar",
  iconUrl: null,
};

const ENDED: DownloadEntry = {
  ...SODIUM,
  id: 1,
  status: "completed",
  failure: null,
  finishedAt: 1_792_764_922,
};

const ALSO_ENDED: DownloadEntry = { ...ENDED, id: 2, name: "Jade" };

const UNREADABLE = { kind: "disk", message: "The history could not be read." };

const IDLE = {
  working: false,
  contentLocked: false,
  label: "Play",
  progress: null,
  cancellable: false,
} as unknown as MainAction;

const INSTALLING = {
  working: true,
  contentLocked: true,
  label: "Installing 1.3.4",
  progress: { ...labelOnly("Downloading"), done: 40, total: 100 },
  cancellable: true,
} as unknown as MainAction;

function run(instance: string): RunningDownload {
  return {
    ...SODIUM,
    instance,
    more: 0,
    running: true,
    step: "content",
    waiting: null,
    cancellable: true,
    progress: { done: 40, total: 100, filesDone: 1, filesTotal: 3 },
  };
}

function start(commands: Commands = {}, action: MainAction = IDLE) {
  const shown = { action };
  const rendered = renderHookWith(
    () => useDownloads("first", "Createrington", shown.action),
    {
      downloads_running: { runs: [], revision: 1 },
      downloads_history: [ENDED],
      ...commands,
    },
  );
  return {
    ...rendered,
    become: (next: MainAction) => {
      shown.action = next;
      rendered.rerender();
    },
  };
}

beforeEach(() => {
  vi.mocked(showFailure).mockReset();
});

describe("useDownloads, what is on", () => {
  test("lists the runs the launcher reports, with what each one downloads", async () => {
    const { result } = start({
      downloads_running: { runs: [run("second")], revision: 1 },
    });

    await waitFor(() => expect(result.current.active).toHaveLength(1));

    expect(result.current.active[0]).toMatchObject({
      key: "run-second",
      instance: "second",
      name: "Sodium",
      detail: "Install · sodium.jar",
      queued: false,
      cancellable: true,
    });
  });

  test("follows the runs as the launcher reports them", async () => {
    const { result } = start();
    await waitFor(() => expect(result.current.loading).toBe(false));
    expect(result.current.active).toEqual([]);

    await act(() =>
      emit("downloads-running", { runs: [run("second")], revision: 1 }),
    );
    expect(result.current.active.map((item) => item.key)).toEqual([
      "run-second",
    ]);

    await act(() => emit("downloads-running", { runs: [], revision: 1 }));
    expect(result.current.active).toEqual([]);
  });

  test("shows the work of the open instance until the launcher reports its run, and not again after", async () => {
    const { result, become } = start({}, INSTALLING);
    await waitFor(() => expect(result.current.loading).toBe(false));

    expect(result.current.active).toEqual([
      {
        key: "shown-first",
        instance: "first",
        kind: "modpack",
        name: "Createrington",
        iconUrl: null,
        detail: "Installing 1.3.4",
        queued: false,
        progress: INSTALLING.progress,
        cancellable: true,
      },
    ]);

    await act(() =>
      emit("downloads-running", { runs: [run("first")], revision: 1 }),
    );
    expect(result.current.active.map((item) => item.key)).toEqual([
      "run-first",
    ]);

    await act(() => emit("downloads-running", { runs: [], revision: 1 }));
    expect(result.current.active).toEqual([]);

    become(IDLE);
    become(INSTALLING);
    expect(result.current.active.map((item) => item.key)).toEqual([
      "shown-first",
    ]);
  });

  test("leaves out work that does not lock the content", async () => {
    const { result } = start({}, { ...INSTALLING, contentLocked: false });
    await waitFor(() => expect(result.current.loading).toBe(false));

    expect(result.current.active).toEqual([]);
  });

  test("lists a download from the moment it is asked for until it ends", async () => {
    const installed = deferred<Installed>();
    const { result } = start({ content_install: () => installed.promise });
    await waitFor(() => expect(result.current.loading).toBe(false));

    let asked: Promise<Installed> | null = null;
    act(() => {
      asked = installContent("second", "modrinth", "file", null, [], SODIUM);
    });

    expect(result.current.active).toEqual([
      expect.objectContaining({
        key: expect.stringMatching(/^pending-\d+$/),
        instance: "second",
        name: "Sodium",
        detail: "Install · sodium.jar",
        queued: false,
        progress: labelOnly("Preparing"),
      }),
    ]);

    await act(async () => {
      installed.resolve({ installed: [], skipped: [] });
      await asked;
    });
    expect(result.current.active).toEqual([]);
  });
});

describe("useDownloads, the history", () => {
  test("is loading until the ended downloads are read", async () => {
    const history = deferred<DownloadEntry[]>();
    const { result } = start({ downloads_history: () => history.promise });

    expect(result.current.loading).toBe(true);
    expect(result.current.history).toEqual([]);

    await act(async () => history.resolve([ENDED]));

    expect(result.current.loading).toBe(false);
    expect(result.current.history).toEqual([ENDED]);
  });

  test("reads the history again when its revision moves, and only then", async () => {
    const { result, backend } = start();
    await waitFor(() => expect(result.current.history).toEqual([ENDED]));

    await act(() =>
      emit("downloads-running", { runs: [run("second")], revision: 1 }),
    );
    expect(backend.argsOf("downloads_history")).toHaveLength(1);

    backend.answer("downloads_history", [ALSO_ENDED, ENDED]);
    await act(() => emit("downloads-running", { runs: [], revision: 2 }));

    await waitFor(() =>
      expect(result.current.history).toEqual([ALSO_ENDED, ENDED]),
    );
    expect(backend.argsOf("downloads_history")).toHaveLength(2);
  });

  test("hands on the failure when the history cannot be read, and reads again on retry", async () => {
    const { result, backend } = start({
      downloads_history: fails(UNREADABLE),
    });

    await waitFor(() => expect(result.current.failed).toBe(true));
    expect(result.current.error).toEqual(UNREADABLE);
    expect(result.current.loading).toBe(false);

    backend.answer("downloads_history", [ENDED]);
    act(() => result.current.retry());

    await waitFor(() => expect(result.current.history).toEqual([ENDED]));
    expect(result.current.failed).toBe(false);
    expect(result.current.error).toBeNull();
  });

  test("forgets entries at once and tells the launcher which", async () => {
    const { result, backend } = start({
      downloads_history: [ALSO_ENDED, ENDED],
      downloads_forget: null,
    });
    await waitFor(() => expect(result.current.history).toHaveLength(2));

    act(() => result.current.forget([1]));

    expect(result.current.history).toEqual([ALSO_ENDED]);
    await waitFor(() =>
      expect(backend.argsOf("downloads_forget")).toEqual([{ ids: [1] }]),
    );
    expect(backend.argsOf("downloads_history")).toHaveLength(1);
  });

  test("reads the history again when the launcher could not forget", async () => {
    const { result, backend } = start({
      downloads_forget: fails(UNREADABLE),
    });
    await waitFor(() => expect(result.current.history).toEqual([ENDED]));

    act(() => result.current.forget([1]));
    expect(result.current.history).toEqual([]);

    await waitFor(() => expect(result.current.history).toEqual([ENDED]));
    expect(backend.argsOf("downloads_history")).toHaveLength(2);
  });
});

describe("useDownloads, cancelling", () => {
  test("asks the launcher to stop the run of the instance", async () => {
    const { result, backend } = start({ install_cancel: true });
    await waitFor(() => expect(result.current.loading).toBe(false));

    act(() => result.current.cancel("second"));

    await waitFor(() =>
      expect(backend.argsOf("install_cancel")).toEqual([
        { instance: "second" },
      ]),
    );
    expect(showFailure).not.toHaveBeenCalled();
  });

  test("says why a run could not be stopped", async () => {
    const { result } = start({ install_cancel: fails(UNREADABLE) });
    await waitFor(() => expect(result.current.loading).toBe(false));

    act(() => result.current.cancel("second"));

    await waitFor(() => expect(showFailure).toHaveBeenCalledWith(UNREADABLE));
  });
});
