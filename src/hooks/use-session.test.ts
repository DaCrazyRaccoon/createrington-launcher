import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import type { Account, Profile } from "@/lib/auth";
import { useSession, type Session } from "./use-session";

(
  globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }
).IS_REACT_ACT_ENVIRONMENT = true;

const auth = vi.hoisted(() => ({
  restoreSession: vi.fn(),
  getAccounts: vi.fn(),
}));

vi.mock("@/lib/auth", async (actual) => ({
  ...(await actual<typeof import("@/lib/auth")>()),
  restoreSession: auth.restoreSession,
  getAccounts: auth.getAccounts,
  takeRanOut: () => Promise.resolve([]),
  onMembershipChange: () => () => undefined,
}));

vi.mock("@/lib/packs", () => ({ forgetPacks: vi.fn() }));
vi.mock("@/lib/toasts", () => ({ showFailure: vi.fn() }));

const STEVE: Profile = {
  name: "Steve",
  uuid: "abc",
  skinUrl: null,
  membership: "member",
  appReachable: false,
  offline: true,
};

const LISTED: Account = { uuid: "abc", name: "Steve", skinUrl: null };

function listing(accounts: Account[]) {
  return Promise.resolve({ active: accounts[0]?.uuid ?? null, accounts });
}

async function settleAll() {
  for (let round = 0; round < 5; round++) {
    await act(() => Promise.resolve());
  }
}

describe("useSession while offline", () => {
  let root: Root;
  let latest: Session | null;

  async function start() {
    function Probe() {
      latest = useSession();
      return null;
    }
    root = createRoot(document.createElement("div"));
    act(() => root.render(createElement(Probe)));
    await settleAll();
  }

  async function aMinuteLater() {
    act(() => vi.advanceTimersByTime(60_000));
    await settleAll();
  }

  beforeEach(() => {
    vi.useFakeTimers();
    latest = null;
    auth.restoreSession.mockReset().mockResolvedValueOnce(STEVE);
    auth.getAccounts.mockReset().mockImplementation(() => listing([LISTED]));
  });

  afterEach(() => {
    act(() => root.unmount());
    vi.useRealTimers();
  });

  test("goes back online when the retry answers with a profile online", async () => {
    await start();
    auth.restoreSession.mockResolvedValueOnce({
      ...STEVE,
      offline: false,
      appReachable: true,
    });

    await aMinuteLater();

    expect(latest?.view).toEqual({
      status: "signed-in",
      profile: { ...STEVE, offline: false, appReachable: true },
    });
  });

  test("signs out when the retry fails and the account has left the list", async () => {
    await start();
    const notOwned = { kind: "not-owned", message: "Not owned" };
    auth.restoreSession.mockRejectedValueOnce(notOwned);
    auth.getAccounts.mockImplementation(() => listing([]));

    await aMinuteLater();

    expect(latest?.view).toEqual({ status: "signed-out", error: notOwned });
  });

  test("stays signed in offline when the retry fails and the account is still listed", async () => {
    await start();
    auth.restoreSession.mockRejectedValueOnce({
      kind: "response",
      message: "Unreadable",
    });

    await aMinuteLater();

    expect(latest?.view).toEqual({ status: "signed-in", profile: STEVE });
  });
});
