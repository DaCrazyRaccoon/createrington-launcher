import { screen } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { Account, Profile } from "@/lib/auth";
import { renderWith } from "@/test/render";
import { AccountMenu } from "./AccountMenu";

const STEVE: Profile = {
  name: "Steve",
  uuid: "0a1b2c3d-0000-4000-8000-000000000001",
  skinUrl: null,
  skinTexture: null,
  skinVariant: "classic",
  membership: "member",
  appReachable: true,
  offline: false,
};

const STEVE_LISTED: Account = {
  uuid: "0A1B2C3D000040008000000000000001",
  name: "Steve",
  skinUrl: null,
  skinVariant: "classic",
};
const ALEX: Account = {
  uuid: "alex-uuid",
  name: "Alex",
  skinUrl: null,
  skinVariant: "classic",
};

interface Setup {
  accounts?: Account[];
  downloading?: boolean;
  version?: string | null;
  releaseNotes?: boolean;
}

async function openMenu({
  accounts = [STEVE_LISTED, ALEX],
  downloading = false,
  version = null,
  releaseNotes = true,
}: Setup = {}) {
  const onSwitch = vi.fn();
  const onSignOut = vi.fn();
  const onSkins = vi.fn();
  const onReleaseNotes = vi.fn();
  const rendered = renderWith(
    <AccountMenu
      collapsed={false}
      profile={STEVE}
      accounts={accounts}
      downloading={downloading}
      version={version}
      current={false}
      onSkins={onSkins}
      onSwitch={onSwitch}
      onSignOut={onSignOut}
      onReleaseNotes={releaseNotes ? onReleaseNotes : undefined}
    />,
  );
  await rendered.user.click(screen.getByRole("button", { name: /Steve/ }));
  return { ...rendered, onSwitch, onSignOut, onSkins, onReleaseNotes };
}

function items(): (string | null)[] {
  return screen.getAllByRole("menuitem").map((item) => item.textContent);
}

describe("AccountMenu", () => {
  test("lists the other accounts, not the one signed in, and switches to one", async () => {
    const { user, onSwitch } = await openMenu();

    expect(items()).toEqual(["Alex", "Skins", "Sign out"]);
    await user.click(screen.getByRole("menuitem", { name: "Alex" }));

    expect(onSwitch).toHaveBeenCalledExactlyOnceWith("alex-uuid");
  });

  test("opens the skins", async () => {
    const { user, onSkins } = await openMenu();

    await user.click(screen.getByRole("menuitem", { name: "Skins" }));

    expect(onSkins).toHaveBeenCalledOnce();
  });

  test("signs out", async () => {
    const { user, onSignOut } = await openMenu({ accounts: [STEVE_LISTED] });

    expect(items()).toEqual(["Skins", "Sign out"]);
    await user.click(screen.getByRole("menuitem", { name: "Sign out" }));

    expect(onSignOut).toHaveBeenCalledOnce();
  });

  test("holds every change of account back while something downloads", async () => {
    const { user, onSwitch, onSignOut } = await openMenu({ downloading: true });
    const other = screen.getByRole("menuitem", { name: "Alex" });
    const signOut = screen.getByRole("menuitem", { name: "Sign out" });

    expect(other.getAttribute("aria-disabled")).toBe("true");
    expect(signOut.getAttribute("aria-disabled")).toBe("true");
    await user.click(other);
    await user.click(signOut);

    expect(onSwitch).not.toHaveBeenCalled();
    expect(onSignOut).not.toHaveBeenCalled();
  });

  test("still signs the only account out while something downloads", async () => {
    const { user, onSignOut } = await openMenu({
      accounts: [STEVE_LISTED],
      downloading: true,
    });

    await user.click(screen.getByRole("menuitem", { name: "Sign out" }));

    expect(onSignOut).toHaveBeenCalledOnce();
  });

  test("opens the release notes from the version at the bottom", async () => {
    const { user, onReleaseNotes } = await openMenu({ version: "0.5.4" });

    await user.click(
      screen.getByRole("menuitem", { name: "Release notes of version 0.5.4" }),
    );

    expect(onReleaseNotes).toHaveBeenCalledOnce();
  });

  test("shows the version as plain text when there are no notes to open, and none when it is unknown", async () => {
    const plain = await openMenu({ version: "0.5.4", releaseNotes: false });
    expect(screen.getByText("v0.5.4")).toBeTruthy();
    expect(items()).toEqual(["Alex", "Skins", "Sign out"]);
    plain.unmount();

    await openMenu();

    expect(screen.queryByText(/^v\d/)).toBeNull();
  });
});
