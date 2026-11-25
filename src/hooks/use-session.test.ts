import { emit } from "@tauri-apps/api/event";
import { act, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import { showFailure } from "@/components/toasts/show";
import type { Account, AuthFailure, Profile } from "@/lib/auth";
import { deferred, fails, type Commands } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { useSession } from "./use-session";

vi.mock("@/components/toasts/show", () => ({ showFailure: vi.fn() }));

const STEVE: Profile = {
  name: "Steve",
  uuid: "abc",
  skinUrl: null,
  skinTexture: null,
  skinVariant: "classic",
  membership: "member",
  appReachable: true,
  offline: false,
};

const ALEX: Profile = { ...STEVE, name: "Alex", uuid: "def" };
const OFFLINE: Profile = { ...STEVE, appReachable: false, offline: true };

const LISTED: Account = {
  uuid: "abc",
  name: "Steve",
  skinUrl: null,
  skinVariant: "classic",
};
const ALSO_LISTED: Account = {
  uuid: "def",
  name: "Alex",
  skinUrl: null,
  skinVariant: "classic",
};

const NOT_OWNED: AuthFailure = { kind: "not-owned", message: "Not owned" };
const CANCELLED: AuthFailure = { kind: "cancelled", message: "Cancelled" };

function listing(accounts: Account[]) {
  return { active: accounts[0]?.uuid ?? null, accounts };
}

function start(commands: Commands = {}) {
  return renderHookWith(() => useSession(), {
    auth_restore: STEVE,
    auth_accounts: listing([LISTED]),
    auth_ran_out: [],
    ...commands,
  });
}

async function signedIn(commands: Commands = {}) {
  const session = start(commands);
  await waitFor(() =>
    expect(session.result.current.view.status).toBe("signed-in"),
  );
  await waitFor(() =>
    expect(session.result.current.accounts.length).toBeGreaterThan(0),
  );
  return session;
}

beforeEach(() => {
  vi.mocked(showFailure).mockReset();
});

describe("useSession at the start", () => {
  test("restores the stored sign-in and lists the accounts", async () => {
    const { result } = start();

    expect(result.current.view).toEqual({ status: "loading" });
    await waitFor(() =>
      expect(result.current.view).toEqual({
        status: "signed-in",
        profile: STEVE,
      }),
    );
    await waitFor(() => expect(result.current.accounts).toEqual([LISTED]));
  });

  test("is signed out without a word when nothing is stored", async () => {
    const { result } = start({ auth_restore: null });

    await waitFor(() =>
      expect(result.current.view).toEqual({
        status: "signed-out",
        error: null,
      }),
    );
  });

  test("is signed out with the failure when the stored sign-in is refused", async () => {
    const { result } = start({ auth_restore: fails(NOT_OWNED) });

    await waitFor(() =>
      expect(result.current.view).toEqual({
        status: "signed-out",
        error: NOT_OWNED,
      }),
    );
  });

  test("tells the player about each account whose sign-in ran out", async () => {
    start({ auth_ran_out: [ALSO_LISTED] });

    await waitFor(() =>
      expect(showFailure).toHaveBeenCalledWith({
        kind: "session-expired",
        message:
          "The sign-in of Alex has expired. Add the account again to play as it.",
      }),
    );
  });

  test("restores again when asked, loading in between", async () => {
    const { result, backend } = start({ auth_restore: fails(NOT_OWNED) });
    await waitFor(() => expect(result.current.view.status).toBe("signed-out"));

    backend.answer("auth_restore", STEVE);
    act(() => result.current.restore());

    expect(result.current.view).toEqual({ status: "loading" });
    await waitFor(() => expect(result.current.view.status).toBe("signed-in"));
  });
});

describe("useSession signing in", () => {
  test("waits for Microsoft and is signed in with the profile that comes back", async () => {
    const answer = deferred<Profile>();
    const { result } = start({
      auth_restore: null,
      auth_sign_in: () => answer.promise,
    });
    await waitFor(() => expect(result.current.view.status).toBe("signed-out"));

    act(() => result.current.signIn());
    expect(result.current.view).toEqual({ status: "waiting" });

    await act(async () => answer.resolve(STEVE));
    expect(result.current.view).toEqual({
      status: "signed-in",
      profile: STEVE,
    });
  });

  test("shows why a sign-in failed, and nothing when the player cancelled it", async () => {
    const { result, backend } = start({
      auth_restore: null,
      auth_sign_in: fails(NOT_OWNED),
    });
    await waitFor(() => expect(result.current.view.status).toBe("signed-out"));

    act(() => result.current.signIn());
    await waitFor(() =>
      expect(result.current.view).toEqual({
        status: "signed-out",
        error: NOT_OWNED,
      }),
    );

    backend.answer("auth_sign_in", fails(CANCELLED));
    act(() => result.current.signIn());
    await waitFor(() =>
      expect(result.current.view).toEqual({
        status: "signed-out",
        error: null,
      }),
    );
  });

  test("a sign-in that answers after a newer one is dropped", async () => {
    const first = deferred<Profile>();
    const { result, backend } = start({
      auth_restore: null,
      auth_sign_in: () => first.promise,
    });
    await waitFor(() => expect(result.current.view.status).toBe("signed-out"));
    act(() => result.current.signIn());

    backend.answer("auth_sign_in", ALEX);
    act(() => result.current.signIn());
    await waitFor(() =>
      expect(result.current.view).toEqual({
        status: "signed-in",
        profile: ALEX,
      }),
    );

    await act(async () => first.resolve(STEVE));
    expect(result.current.view).toEqual({ status: "signed-in", profile: ALEX });
  });

  test("cancelling asks the launcher to stop waiting", async () => {
    const { result, backend } = start({
      auth_restore: null,
      auth_cancel_sign_in: null,
    });
    await waitFor(() => expect(result.current.view.status).toBe("signed-out"));

    act(() => result.current.cancelSignIn());

    await waitFor(() =>
      expect(backend.argsOf("auth_cancel_sign_in")).toHaveLength(1),
    );
  });

  test("a refusal from elsewhere signs out with it unless the sign-in still restores", async () => {
    const { result, backend } = await signedIn();

    act(() => result.current.refuse(NOT_OWNED));
    await act(async () => undefined);
    expect(result.current.view.status).toBe("signed-in");

    backend.answer("auth_restore", null);
    act(() => result.current.refuse(NOT_OWNED));
    await waitFor(() =>
      expect(result.current.view).toEqual({
        status: "signed-out",
        error: NOT_OWNED,
      }),
    );
  });
});

describe("useSession with several accounts", () => {
  test("adding an account signs in as it and lists it", async () => {
    const answer = deferred<Profile>();
    const { result, backend } = await signedIn({
      auth_sign_in: () => answer.promise,
    });

    act(() => result.current.addAccount());
    expect(result.current.adding).toBe(true);
    expect(result.current.view).toEqual({
      status: "signed-in",
      profile: STEVE,
    });

    backend.answer("auth_accounts", listing([ALSO_LISTED, LISTED]));
    await act(async () => answer.resolve(ALEX));

    expect(result.current.adding).toBe(false);
    expect(result.current.view).toEqual({ status: "signed-in", profile: ALEX });
    await waitFor(() =>
      expect(result.current.accounts).toEqual([ALSO_LISTED, LISTED]),
    );
  });

  test("an account that could not be added leaves the player signed in and says why", async () => {
    const { result, backend } = await signedIn({
      auth_sign_in: fails(NOT_OWNED),
    });

    act(() => result.current.addAccount());
    await waitFor(() => expect(showFailure).toHaveBeenCalledWith(NOT_OWNED));
    expect(result.current.adding).toBe(false);
    expect(result.current.view.status).toBe("signed-in");

    vi.mocked(showFailure).mockReset();
    backend.answer("auth_sign_in", fails(CANCELLED));
    act(() => result.current.addAccount());
    await waitFor(() => expect(backend.argsOf("auth_sign_in")).toHaveLength(2));
    await waitFor(() => expect(result.current.adding).toBe(false));
    expect(showFailure).not.toHaveBeenCalled();
  });

  test("switching shows the other account at once and renews its sign-in", async () => {
    const renewed = deferred<Profile | null>();
    const { result, backend } = await signedIn({ auth_switch: ALEX });
    backend.answer("auth_restore", () => renewed.promise);

    act(() => result.current.switchTo("def"));
    await waitFor(() =>
      expect(result.current.view).toEqual({
        status: "signed-in",
        profile: ALEX,
      }),
    );
    expect(backend.argsOf("auth_switch")).toEqual([{ account: "def" }]);

    const banned: Profile = { ...ALEX, membership: "banned" };
    await act(async () => renewed.resolve(banned));
    expect(result.current.view).toEqual({
      status: "signed-in",
      profile: banned,
    });
  });

  test("a switch that fails stays on the account and says why", async () => {
    const { result } = await signedIn({ auth_switch: fails(NOT_OWNED) });

    act(() => result.current.switchTo("def"));

    await waitFor(() => expect(showFailure).toHaveBeenCalledWith(NOT_OWNED));
    expect(result.current.view).toEqual({
      status: "signed-in",
      profile: STEVE,
    });
  });

  test("signing out of the last account ends signed out", async () => {
    const { result, backend } = await signedIn({ auth_sign_out: null });

    act(() => result.current.signOut());

    await waitFor(() =>
      expect(result.current.view).toEqual({
        status: "signed-out",
        error: null,
      }),
    );
    expect(backend.argsOf("auth_sign_out")).toEqual([{ account: null }]);
  });

  test("signing out of the shown account moves on to the one that is left", async () => {
    const { result, backend } = await signedIn({ auth_sign_out: ALEX });
    backend.answer("auth_restore", ALEX);

    act(() => result.current.signOut("ABC"));

    await waitFor(() =>
      expect(result.current.view).toEqual({
        status: "signed-in",
        profile: ALEX,
      }),
    );
  });

  test("signing out of another account keeps the shown one and lists again", async () => {
    const { result, backend } = await signedIn({
      auth_accounts: listing([LISTED, ALSO_LISTED]),
      auth_sign_out: STEVE,
    });
    backend.answer("auth_accounts", listing([LISTED]));

    act(() => result.current.signOut("def"));

    await waitFor(() => expect(result.current.accounts).toEqual([LISTED]));
    expect(result.current.view).toEqual({
      status: "signed-in",
      profile: STEVE,
    });
    expect(backend.argsOf("auth_restore")).toHaveLength(1);
  });
});

describe("useSession and the membership", () => {
  test("follows the membership the launcher reports", async () => {
    const { result } = await signedIn();

    await act(() => emit("membership", "banned"));

    expect(result.current.view).toEqual({
      status: "signed-in",
      profile: { ...STEVE, membership: "banned" },
    });
  });

  test("asks the app again when a turned away player comes back to the window, once a minute at most", async () => {
    const { result, backend } = await signedIn({
      auth_restore: { ...STEVE, membership: "not-a-member" },
    });
    backend.answer("auth_restore", STEVE);

    act(() => {
      window.dispatchEvent(new Event("focus"));
    });
    expect(result.current.retrying).toBe(true);
    act(() => {
      window.dispatchEvent(new Event("focus"));
    });

    await waitFor(() =>
      expect(result.current.view).toEqual({
        status: "signed-in",
        profile: STEVE,
      }),
    );
    await waitFor(() => expect(result.current.retrying).toBe(false));
    expect(backend.argsOf("auth_restore")).toHaveLength(2);
  });

  test("a member is not asked about again on focus", async () => {
    const { backend } = await signedIn();

    act(() => {
      window.dispatchEvent(new Event("focus"));
    });
    await act(async () => undefined);

    expect(backend.argsOf("auth_restore")).toHaveLength(1);
  });
});

describe("useSession while offline", () => {
  async function settleAll() {
    for (let round = 0; round < 5; round++) {
      await act(() => Promise.resolve());
    }
  }

  async function startOffline() {
    const session = start({ auth_restore: OFFLINE });
    await settleAll();
    return session;
  }

  async function aMinuteLater() {
    act(() => vi.advanceTimersByTime(60_000));
    await settleAll();
  }

  beforeEach(() => {
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  test("goes back online when the retry answers with a profile online", async () => {
    const { result, backend } = await startOffline();
    backend.answer("auth_restore", STEVE);

    await aMinuteLater();

    expect(result.current.view).toEqual({
      status: "signed-in",
      profile: STEVE,
    });
  });

  test("retries as soon as the system says it is online", async () => {
    const { result, backend } = await startOffline();
    backend.answer("auth_restore", STEVE);

    act(() => {
      window.dispatchEvent(new Event("online"));
    });
    await settleAll();

    expect(result.current.view).toEqual({
      status: "signed-in",
      profile: STEVE,
    });
  });

  test("signs out when the retry fails and the account has left the list", async () => {
    const { result, backend } = await startOffline();
    backend.answer("auth_restore", fails(NOT_OWNED));
    backend.answer("auth_accounts", listing([]));

    await aMinuteLater();

    expect(result.current.view).toEqual({
      status: "signed-out",
      error: NOT_OWNED,
    });
  });

  test("stays signed in offline when the retry fails and the account is still listed", async () => {
    const { result, backend } = await startOffline();
    backend.answer(
      "auth_restore",
      fails({ kind: "response", message: "Unreadable" }),
    );

    await aMinuteLater();

    expect(result.current.view).toEqual({
      status: "signed-in",
      profile: OFFLINE,
    });
  });
});
