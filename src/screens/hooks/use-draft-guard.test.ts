import { emit } from "@tauri-apps/api/event";
import { act, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, test, vi } from "vitest";
import type { InstanceState } from "@/hooks/use-instance";
import type { Navigation, Page } from "@/hooks/use-navigation";
import type { Account } from "@/lib/auth";
import { followCloseRequests } from "@/lib/window";
import { renderHookWith } from "@/test/render";
import { useDraftGuard } from "./use-draft-guard";

const STEVE: Account = {
  uuid: "abc-def",
  name: "Steve",
  skinUrl: null,
  skinVariant: "classic",
};
const ALEX: Account = {
  uuid: "123-456",
  name: "Alex",
  skinUrl: null,
  skinVariant: "classic",
};

let stopFollowing: () => void = () => undefined;

afterEach(() => stopFollowing());

interface Setup {
  page?: Page;
  settingsOpen?: boolean;
  settingsHeld?: boolean;
  optionsHeld?: boolean;
  hidden?: Page[];
  accounts?: Account[];
}

function start(setup: Setup = {}) {
  const go = vi.fn();
  const back = vi.fn();
  const forward = vi.fn();
  const run = vi.fn();
  const signOut = vi.fn();
  const settingsHolds = vi.fn(() => setup.settingsHeld ?? false);
  const optionsHolds = vi.fn(() => setup.optionsHeld ?? false);
  const navigation = {
    page: setup.page ?? "overview",
    go,
    back,
    forward,
  } as unknown as Navigation;
  const state = {
    action: { run },
    settings: { draft: { holds: settingsHolds } },
    options: { draft: { holds: optionsHolds } },
    session: { accounts: setup.accounts ?? [STEVE], signOut },
    hidden: setup.hidden ?? [],
  } as unknown as InstanceState;
  const { result, backend } = renderHookWith(
    () =>
      useDraftGuard({
        navigation,
        state,
        settingsOpen: setup.settingsOpen ?? false,
      }),
    { "plugin:window|destroy": null, window_hide_for_game: false },
  );
  stopFollowing = followCloseRequests();
  return {
    guard: result.current,
    backend,
    go,
    back,
    forward,
    run,
    signOut,
    settingsHolds,
    optionsHolds,
  };
}

describe("useDraftGuard, what holds the player", () => {
  test("nothing holds while no form has unsaved changes", () => {
    const { guard, go, back, forward, run } = start({ page: "options" });

    expect(guard.stays()).toBe(false);
    guard.navigation.go("saves");
    guard.navigation.back();
    guard.navigation.forward();
    guard.run();

    expect(go).toHaveBeenCalledWith("saves");
    expect(back).toHaveBeenCalledTimes(1);
    expect(forward).toHaveBeenCalledTimes(1);
    expect(run).toHaveBeenCalledTimes(1);
  });

  test("unsaved Options hold every way off the Options page", () => {
    const { guard, go, back, forward, run } = start({
      page: "options",
      optionsHeld: true,
    });

    expect(guard.stays()).toBe(true);
    guard.navigation.go("saves");
    guard.navigation.back();
    guard.navigation.forward();
    guard.run();

    expect(go).not.toHaveBeenCalled();
    expect(back).not.toHaveBeenCalled();
    expect(forward).not.toHaveBeenCalled();
    expect(run).not.toHaveBeenCalled();
  });

  test("the Options form is not asked on another page", () => {
    const { guard, go, optionsHolds } = start({
      page: "saves",
      optionsHeld: true,
    });

    guard.navigation.go("overview");

    expect(go).toHaveBeenCalledWith("overview");
    expect(optionsHolds).not.toHaveBeenCalled();
  });

  test("unsaved Settings hold while the dialog is open, and are not asked while it is closed", () => {
    const open = start({ settingsOpen: true, settingsHeld: true });
    open.guard.navigation.go("saves");
    expect(open.go).not.toHaveBeenCalled();

    const closed = start({ settingsOpen: false, settingsHeld: true });
    closed.guard.navigation.go("saves");
    expect(closed.go).toHaveBeenCalledWith("saves");
    expect(closed.settingsHolds).not.toHaveBeenCalled();
  });

  test("going to the page that is shown is let through without asking the form", () => {
    const { guard, go, optionsHolds } = start({
      page: "options",
      optionsHeld: true,
    });

    guard.navigation.go("options");

    expect(go).toHaveBeenCalledWith("options");
    expect(optionsHolds).not.toHaveBeenCalled();
  });

  test("a hidden page is never gone to", () => {
    const { guard, go } = start({ hidden: ["schematics"] });

    guard.navigation.go("schematics");

    expect(go).not.toHaveBeenCalled();
  });
});

describe("useDraftGuard, signing out", () => {
  test("signing out of the only account is held by unsaved changes", () => {
    const { guard, signOut } = start({ page: "options", optionsHeld: true });

    guard.signOut("ABCDEF");

    expect(signOut).not.toHaveBeenCalled();
  });

  test("signing out of one of several accounts goes through without asking the form", () => {
    const { guard, signOut, optionsHolds } = start({
      page: "options",
      optionsHeld: true,
      accounts: [STEVE, ALEX],
    });

    guard.signOut("123-456");

    expect(signOut).toHaveBeenCalledWith("123-456");
    expect(optionsHolds).not.toHaveBeenCalled();
  });

  test("signing out of the only account goes through when nothing is unsaved", () => {
    const { guard, signOut } = start({ page: "options" });

    guard.signOut("abc-def");

    expect(signOut).toHaveBeenCalledWith("abc-def");
  });
});

describe("useDraftGuard, closing the window", () => {
  test("lets the window close when nothing is unsaved", async () => {
    const { backend } = start({ page: "options" });
    await act(async () => undefined);

    await act(() => emit("tauri://close-requested", null));

    await waitFor(() =>
      expect(backend.argsOf("plugin:window|destroy")).toHaveLength(1),
    );
  });

  test("keeps the window open while a form has unsaved changes", async () => {
    const { backend, optionsHolds } = start({
      page: "options",
      optionsHeld: true,
    });
    await act(async () => undefined);

    await act(() => emit("tauri://close-requested", null));

    await waitFor(() => expect(optionsHolds).toHaveBeenCalledTimes(1));
    await act(async () => undefined);
    expect(backend.argsOf("plugin:window|destroy")).toHaveLength(0);
  });
});
