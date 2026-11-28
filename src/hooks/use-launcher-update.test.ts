import { emit } from "@tauri-apps/api/event";
import { act, waitFor } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import { invoke } from "@/lib/invoke";
import type { UpdateOffer } from "@/lib/update";
import { deferred, fails, type Commands } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { useLauncherUpdate } from "./use-launcher-update";

const OFFER: UpdateOffer = {
  version: "0.5.1",
  required: false,
  manual: false,
  automatic: false,
};

const NO_SPACE = { kind: "disk", message: "No space left." };
const UNSAFE = {
  kind: "update-signature",
  message: "The update failed its safety check and was not installed.",
};
const GAME_RUNNING = {
  kind: "update-game-running",
  message: "Minecraft is running. Close it, then update the launcher.",
};

function start(commands: Commands) {
  return renderHookWith(() => useLauncherUpdate(), {
    update_at_start: false,
    update_progress: null,
    ...commands,
  });
}

describe("useLauncherUpdate", () => {
  test("offers the newer version the check found", async () => {
    const { result } = start({ update_check: OFFER });

    expect(result.current.checking).toBe(true);
    await waitFor(() => expect(result.current.checking).toBe(false));

    expect(result.current.available).toMatchObject({
      version: "0.5.1",
      manual: false,
    });
    expect(result.current.available?.state.status).toBe("offered");
    expect(result.current.required).toBe(false);
    expect(result.current.holding).toBe(false);
  });

  test("offers nothing when the launcher is current or the check fails", async () => {
    const current = start({ update_check: null });
    await waitFor(() => expect(current.result.current.checking).toBe(false));
    expect(current.result.current.available).toBeNull();
    current.unmount();

    const failed = start({ update_check: fails(NO_SPACE) });
    await waitFor(() => expect(failed.result.current.checking).toBe(false));
    expect(failed.result.current.available).toBeNull();
  });

  test("holds the start until the first check has settled when updates install at start", async () => {
    const check = deferred<UpdateOffer | null>();
    const { result } = start({
      update_at_start: true,
      update_check: () => check.promise,
    });

    expect(result.current.holding).toBe(true);
    await act(async () => check.resolve(OFFER));

    await waitFor(() => expect(result.current.holding).toBe(false));
    expect(result.current.available?.state.status).toBe("offered");
  });

  test("installs an automatic update at once and follows its download", async () => {
    const install = deferred<void>();
    const { result, backend } = start({
      update_at_start: true,
      update_check: { ...OFFER, automatic: true },
      update_install: () => install.promise,
    });

    await waitFor(() =>
      expect(result.current.available?.state.status).toBe("installing"),
    );
    expect(result.current.holding).toBe(true);
    await waitFor(() =>
      expect(backend.argsOf("update_progress")).toHaveLength(1),
    );
    await act(() =>
      emit("update-progress", { downloaded: 5, total: 10, whole: false }),
    );

    const downloading = {
      status: "installing",
      progress: { downloaded: 5, total: 10, whole: false },
    };
    expect(result.current.available?.state).toEqual(downloading);
    await act(() => emit("update-progress", null));
    expect(result.current.available?.state).toEqual(downloading);
    expect(backend.argsOf("update_install")).toHaveLength(1);
  });

  test("installs on request, once, and keeps an install that is already running", async () => {
    const { result, backend } = start({
      update_check: OFFER,
      update_install: fails({ kind: "update-running", message: "x" }),
    });
    await waitFor(() =>
      expect(result.current.available?.state.status).toBe("offered"),
    );

    act(() => result.current.install());
    act(() => result.current.install());

    expect(result.current.available?.state.status).toBe("installing");
    await waitFor(() =>
      expect(backend.argsOf("update_install")).toHaveLength(1),
    );
    await act(() => new Promise<void>((done) => setTimeout(done, 20)));
    expect(result.current.available?.state.status).toBe("installing");
  });

  test("says why an update could not be installed and lets it be tried again", async () => {
    const { result, backend } = start({
      update_at_start: true,
      update_check: { ...OFFER, automatic: true },
      update_install: fails(NO_SPACE),
    });

    await waitFor(() =>
      expect(result.current.available?.state.status).toBe("failed"),
    );
    expect(result.current.available?.state).toEqual({
      status: "failed",
      error: "No space left.",
      downloadHelps: true,
    });
    expect(result.current.holding).toBe(false);
    const install = deferred<void>();
    backend.answer("update_install", () => install.promise);

    act(() => result.current.install());

    expect(result.current.available?.state.status).toBe("installing");
    await waitFor(() =>
      expect(backend.argsOf("update_install")).toHaveLength(2),
    );
  });

  test("lets the start go on when the player stops an automatic update, and offers it again", async () => {
    let refuse: (failure: unknown) => void = () => undefined;
    const install = new Promise<void>((_, reject) => {
      refuse = reject;
    });
    const { result, backend } = start({
      update_at_start: true,
      update_check: { ...OFFER, automatic: true },
      update_install: () => install,
      update_stop: () => {
        refuse({ kind: "update-stopped", message: "x" });
        return null;
      },
    });
    await waitFor(() =>
      expect(result.current.available?.state.status).toBe("installing"),
    );
    expect(result.current.holding).toBe(true);

    act(() => result.current.stop());

    await waitFor(() => expect(result.current.holding).toBe(false));
    expect(result.current.available?.state).toEqual({ status: "offered" });
    backend.answer("update_install", fails(NO_SPACE));
    act(() => result.current.install());
    await waitFor(() =>
      expect(backend.argsOf("update_install")).toHaveLength(2),
    );
  });

  test("keeps an update that installs through a later check", async () => {
    const install = deferred<void>();
    const { result, backend } = start({
      update_check: OFFER,
      update_install: () => install.promise,
    });
    await waitFor(() =>
      expect(result.current.available?.state.status).toBe("offered"),
    );
    act(() => result.current.install());
    backend.answer("update_check", null);

    act(() => result.current.recheck());

    expect(result.current.checking).toBe(true);
    await waitFor(() => expect(result.current.checking).toBe(false));
    expect(result.current.available?.state.status).toBe("installing");
  });

  test("downloads an update this launcher cannot install itself, once, and says where it is", async () => {
    const download = deferred<string>();
    const { result, backend } = start({
      update_check: { ...OFFER, manual: true },
      update_download: () => download.promise,
    });
    await waitFor(() =>
      expect(result.current.available?.state.status).toBe("offered"),
    );

    act(() => result.current.install());
    act(() => result.current.download());

    expect(result.current.available?.state.status).toBe("saving");
    await waitFor(() =>
      expect(backend.argsOf("update_progress")).toHaveLength(1),
    );
    await act(() =>
      emit("update-progress", { downloaded: 5, total: 10, whole: false }),
    );
    expect(result.current.available?.state).toEqual({
      status: "saving",
      progress: { downloaded: 5, total: 10, whole: false },
    });
    await act(async () => download.resolve("/home/player/Downloads"));

    expect(result.current.available?.state).toEqual({
      status: "saved",
      folder: "/home/player/Downloads",
    });
    expect(backend.argsOf("update_download")).toHaveLength(1);
    expect(backend.argsOf("update_install")).toHaveLength(0);
    expect(backend.argsOf("link_open")).toHaveLength(0);
  });

  test("downloads the installer after a failed update and keeps the download through a later check", async () => {
    const download = deferred<string>();
    const { result, backend } = start({
      update_check: OFFER,
      update_install: fails(NO_SPACE),
      update_download: () => download.promise,
    });
    await waitFor(() =>
      expect(result.current.available?.state.status).toBe("offered"),
    );
    act(() => result.current.install());
    await waitFor(() =>
      expect(result.current.available?.state.status).toBe("failed"),
    );

    act(() => result.current.download());
    backend.answer("update_check", null);
    act(() => result.current.recheck());
    await waitFor(() => expect(result.current.checking).toBe(false));

    expect(result.current.available?.state.status).toBe("saving");
    await act(async () => download.resolve("C:\\Users\\player\\Downloads"));
    expect(result.current.available?.state).toEqual({
      status: "saved",
      folder: "C:\\Users\\player\\Downloads",
    });
  });

  test("an update refused while a game runs offers no download", async () => {
    const { result } = start({
      update_check: OFFER,
      update_install: fails(GAME_RUNNING),
    });
    await waitFor(() =>
      expect(result.current.available?.state.status).toBe("offered"),
    );

    act(() => result.current.install());
    await waitFor(() =>
      expect(result.current.available?.state).toEqual({
        status: "failed",
        error: GAME_RUNNING.message,
        downloadHelps: false,
      }),
    );
  });

  test("marks an update that failed its safety check, whether it was installed or downloaded", async () => {
    const { result } = start({
      update_check: OFFER,
      update_install: fails(UNSAFE),
      update_download: fails(UNSAFE),
    });
    await waitFor(() =>
      expect(result.current.available?.state.status).toBe("offered"),
    );
    const unsafe = {
      status: "failed",
      error: UNSAFE.message,
      downloadHelps: false,
    };

    act(() => result.current.install());
    await waitFor(() =>
      expect(result.current.available?.state).toEqual(unsafe),
    );
    act(() => result.current.download());
    expect(result.current.available?.state.status).toBe("saving");

    await waitFor(() =>
      expect(result.current.available?.state).toEqual(unsafe),
    );
  });

  test("requires the update the check says is required", async () => {
    const { result } = start({ update_check: { ...OFFER, required: true } });

    await waitFor(() => expect(result.current.required).toBe(true));
    expect(result.current.available?.state.status).toBe("offered");
  });

  test("requires an update and looks for it when a command is refused for an old launcher", async () => {
    const { result, backend } = start({
      update_check: null,
      pack_state: fails({ kind: "update-required", message: "Update first." }),
    });
    await waitFor(() => expect(result.current.checking).toBe(false));
    backend.answer("update_check", { ...OFFER, required: true });

    await act(() => invoke("pack_state").catch(() => undefined));

    expect(result.current.required).toBe(true);
    await waitFor(() => expect(result.current.checking).toBe(false));
    expect(result.current.available).toMatchObject({ version: "0.5.1" });
    expect(backend.argsOf("update_check")).toHaveLength(2);
  });
});
