import { emit } from "@tauri-apps/api/event";
import { act, screen, waitFor } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { LauncherUpdate } from "@/hooks/use-launcher-update";
import type { Session, SessionView } from "@/hooks/use-session";
import { lastSpoken } from "@/lib/announce";
import type { Profile, SignInStep } from "@/lib/auth";
import type { Commands } from "@/test/backend";
import { renderWith } from "@/test/render";
import { SignInScreen } from "./SignInScreen";

vi.mock("@/components/toasts/show", () => ({ showFailure: vi.fn() }));

const SIGN_IN_HINT =
  "Sign in with the Microsoft account you play Minecraft with.";
const BROWSER_HINT = "Finish signing in in your browser.";

const NO_UPDATE: LauncherUpdate = {
  available: null,
  required: false,
  checking: false,
  holding: false,
  install: () => undefined,
  download: () => undefined,
  stop: () => undefined,
  recheck: () => undefined,
};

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

function sessionWith(view: SessionView): Session {
  return {
    view,
    accounts: [],
    adding: false,
    retrying: false,
    restore: vi.fn(),
    retryApp: vi.fn(),
    signIn: vi.fn(),
    cancelSignIn: vi.fn(),
    signOut: vi.fn(),
    switchTo: vi.fn(),
    addAccount: vi.fn(),
    cancelAdding: vi.fn(),
    refuse: vi.fn(),
    worn: vi.fn(),
  };
}

function renderScreen(view: SessionView, commands: Commands = {}) {
  const session = sessionWith(view);
  const rendered = renderWith(
    <SignInScreen session={session} info={null} update={NO_UPDATE} />,
    { auth_step: null, ...commands },
  );
  return { ...rendered, session };
}

function bar(): HTMLElement {
  return screen.getByRole("progressbar", { hidden: true });
}

async function reported(step: SignInStep | null) {
  await act(() => emit("sign-in-step", step));
}

describe("SignInScreen, signed out", () => {
  test("asks for the Microsoft account and starts the sign-in", async () => {
    const { user, session } = renderScreen({
      status: "signed-out",
      error: null,
    });

    expect(screen.getByText(SIGN_IN_HINT)).toBeTruthy();
    expect(screen.queryByRole("alert")).toBeNull();
    expect(screen.queryByRole("progressbar")).toBeNull();
    await user.click(
      screen.getByRole("button", { name: "Sign in with Microsoft" }),
    );

    expect(session.signIn).toHaveBeenCalledOnce();
  });

  test("reads out why the last sign-in failed in place of the hint", () => {
    renderScreen({
      status: "signed-out",
      error: { kind: "not-owned", message: "This account owns no Minecraft." },
    });

    expect(screen.getByRole("alert").textContent).toBe(
      "This account owns no Minecraft.",
    );
    expect(screen.queryByText(SIGN_IN_HINT)).toBeNull();
    expect(screen.queryByRole("button", { name: "Try again" })).toBeNull();
  });

  test("offers to try the stored sign-in again when the app could not be reached", async () => {
    const { user, session } = renderScreen({
      status: "signed-out",
      error: { kind: "app-unavailable", message: "Createrington is down." },
    });

    await user.click(screen.getByRole("button", { name: "Try again" }));

    expect(session.restore).toHaveBeenCalledOnce();
    expect(session.signIn).not.toHaveBeenCalled();
  });
});

describe("SignInScreen, signing in", () => {
  test("points at the browser while Microsoft is waited for, and cancels", async () => {
    const { user, session } = renderScreen({ status: "waiting" });

    expect(await screen.findByText(BROWSER_HINT)).toBeTruthy();
    expect(lastSpoken().text).toBe(BROWSER_HINT);
    expect(screen.queryByRole("button", { name: /Sign in/ })).toBeNull();
    await user.click(screen.getByRole("button", { name: "Cancel" }));

    expect(session.cancelSignIn).toHaveBeenCalledOnce();
  });

  test("shows how far the sign-in is once the launcher reports a step", async () => {
    renderScreen({ status: "waiting" }, { auth_step: "minecraft" });

    await waitFor(() =>
      expect(bar().getAttribute("aria-valuetext")).toBe("Signing in"),
    );
    expect(bar().getAttribute("aria-valuenow")).toBe("57");
    expect(screen.queryByText(BROWSER_HINT)).toBeNull();
    expect(screen.queryByRole("button", { name: "Cancel" })).toBeNull();
  });

  test("never steps back when a later report names an earlier step", async () => {
    const { backend } = renderScreen({ status: "loading" });
    await waitFor(() => expect(backend.argsOf("auth_step")).toHaveLength(1));

    await reported("membership");
    expect(bar().getAttribute("aria-valuetext")).toBe("Loading resources");
    await reported("microsoft");

    expect(bar().getAttribute("aria-valuetext")).toBe("Loading resources");
    expect(bar().getAttribute("aria-valuenow")).toBe("86");
  });

  test("holds an empty bar while a stored sign-in is restored and no step is known", async () => {
    const { backend } = renderScreen({ status: "loading" });
    await waitFor(() => expect(backend.argsOf("auth_step")).toHaveLength(1));

    expect(bar().getAttribute("aria-valuenow")).toBe("0");
    expect(screen.queryByText(SIGN_IN_HINT)).toBeNull();
    expect(
      screen.queryByRole("button", { name: "Open the log folder" }),
    ).toBeNull();
  });

  test("fills the bar while the instance of a signed-in player is loaded", () => {
    const { backend } = renderScreen({ status: "signed-in", profile: STEVE });

    expect(bar().getAttribute("aria-valuetext")).toBe("Loading resources");
    expect(bar().getAttribute("aria-valuenow")).toBe("100");
    expect(backend.argsOf("auth_step")).toHaveLength(0);
  });
});
