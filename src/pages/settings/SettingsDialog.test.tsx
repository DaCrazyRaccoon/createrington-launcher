import { screen, waitFor } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { Session } from "@/hooks/use-session";
import type { Profile } from "@/lib/auth";
import type { LauncherChange, LauncherValues, Overrides } from "@/lib/settings";
import { deferred, fails, type Commands } from "@/test/backend";
import { renderWith } from "@/test/render";
import { useSettingsForm } from "./hooks/use-settings-form";
import { SettingsDialog } from "./SettingsDialog";

const STORED: LauncherValues = {
  memory: {
    launcherMb: 6144,
    customMb: null,
    minMb: 2048,
    maxMb: 16384,
    stepMb: 512,
  },
  jvm: {
    java: { kind: "launcher", java: null, problem: null },
    extraFlags: "",
    extraFlagsOn: false,
    environment: "",
    environmentOn: false,
  },
  hooks: {
    preLaunch: "",
    preLaunchOn: false,
    wrapper: "",
    wrapperOn: false,
    postExit: "",
    postExitOn: false,
  },
  windowSize: null,
  windowSizeOn: false,
  fullscreen: false,
  whilePlaying: "open",
  backAfterGame: false,
  backupsOnExit: false,
  backupsKept: { count: 5, min: 1, max: 20 },
  discordPresence: true,
  discordShowsModpack: true,
  discordShowsServer: true,
  parallelDownloads: { count: 8, min: 1, max: 16 },
  startPage: "lastOpened",
  serversShown: true,
  savesShown: true,
  screenshotsShown: true,
  schematicsShown: true,
  createringtonPacksShown: true,
  curseforgeShown: true,
  modrinthShown: true,
  defaultSite: "curseforge",
  updateReleases: "release",
  contentUpdatesOnStart: true,
  launcherUpdates: "ask",
  releaseNotesShown: true,
  finishedNotifications: true,
  updateNotifications: true,
  crashNotifications: true,
  failureNotifications: true,
  desktopNotifications: true,
  systemWindowFrame: false,
  verboseLogging: false,
  interfaceScale: { percent: 100, min: 75, max: 150, step: 5 },
  reduceMotion: "system",
  theme: "dark",
};

const PROFILE: Profile = {
  name: "Steve",
  uuid: "abc",
  skinUrl: null,
  membership: "member",
  appReachable: true,
  offline: false,
};

const SESSION: Session = {
  view: { status: "signed-in", profile: PROFILE },
  accounts: [],
  adding: false,
  retrying: false,
  restore: () => undefined,
  retryApp: () => undefined,
  signIn: () => undefined,
  cancelSignIn: () => undefined,
  signOut: () => undefined,
  switchTo: () => undefined,
  addAccount: () => undefined,
  cancelAdding: () => undefined,
  refuse: () => undefined,
};

const NO_OVERRIDES: Overrides = {
  memory: [],
  java: [],
  flags: [],
  environment: [],
  preLaunch: [],
  wrapper: [],
  postExit: [],
  windowSize: [],
  fullscreen: [],
  backupsOnExit: [],
  backupsKept: [],
};

function Settings() {
  const form = useSettingsForm();
  return (
    <SettingsDialog
      open
      section="notifications"
      info={null}
      form={form}
      profile={PROFILE}
      session={SESSION}
      playing={false}
      busy={false}
      downloading={false}
      onSectionChange={() => undefined}
      onOpenOptions={() => undefined}
      onSignOut={() => undefined}
      onClose={() => undefined}
    />
  );
}

async function renderSettings(commands: Commands = {}) {
  const rendered = renderWith(<Settings />, {
    launcher_settings_get: STORED,
    curseforge_key_status: "none",
    launcher_overrides_get: NO_OVERRIDES,
    ...commands,
  });
  const finished = await screen.findByRole("switch", {
    name: "Finished installs",
  });
  return { ...rendered, finished };
}

function isBarShown(): boolean {
  return (
    screen.getByRole("button", { name: "Save" }).closest("[inert]") === null
  );
}

describe("SettingsDialog", () => {
  test("shows the save bar once a setting changes", async () => {
    const { user, finished } = await renderSettings();
    expect(isBarShown()).toBe(false);

    await user.click(finished);

    expect(finished.getAttribute("aria-checked")).toBe("false");
    expect(isBarShown()).toBe(true);
    expect(screen.getByText("You have unsaved changes")).toBeTruthy();
  });

  test("Revert puts the saved value back and hides the bar", async () => {
    const { user, finished, backend } = await renderSettings();
    await user.click(finished);

    await user.click(screen.getByRole("button", { name: "Revert" }));

    expect(finished.getAttribute("aria-checked")).toBe("true");
    expect(isBarShown()).toBe(false);
    expect(backend.argsOf("launcher_settings_save")).toHaveLength(0);
  });

  test("Save sends only the change and hides the bar once it is stored", async () => {
    const saved = deferred<LauncherValues>();
    const { user, finished, backend } = await renderSettings({
      launcher_settings_save: () => saved.promise,
    });
    await user.click(finished);

    await user.click(screen.getByRole("button", { name: "Save" }));

    const [{ change }] = backend.argsOf("launcher_settings_save") as {
      change: LauncherChange;
    }[];
    expect(change).toEqual({ finishedNotifications: false });
    expect(isBarShown()).toBe(true);
    saved.resolve({ ...STORED, finishedNotifications: false });
    await waitFor(() => expect(isBarShown()).toBe(false));
    expect(finished.getAttribute("aria-checked")).toBe("false");
  });

  test("a failed save keeps the change and names the problem", async () => {
    const { user, finished } = await renderSettings({
      launcher_settings_save: fails({
        kind: "io",
        message: "The settings file is read-only.",
      }),
    });
    await user.click(finished);

    await user.click(screen.getByRole("button", { name: "Save" }));

    expect(
      await screen.findByText("The settings file is read-only."),
    ).toBeTruthy();
    expect(isBarShown()).toBe(true);
    expect(finished.getAttribute("aria-checked")).toBe("false");
  });
});
