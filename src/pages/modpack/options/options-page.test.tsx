import { i18n } from "@lingui/core";
import { screen, waitFor, within } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { LogShare } from "@/hooks/use-log-share";
import type { MainAction } from "@/hooks/use-main-action";
import type { Modpack } from "@/lib/modpack";
import type { InstanceOptions, OptionsChange } from "@/lib/settings";
import { SETTINGS } from "@/lib/settings-search";
import {
  useOptionsForm,
  type OptionsForm,
} from "@/pages/modpack/options/hooks/use-options-form";
import { fails, type Commands } from "@/test/backend";
import { OPTIONS } from "@/test/options";
import { renderWith } from "@/test/render";
import { OptionsPage } from "./options-page";

const MODPACK: Modpack = {
  name: "Createrington",
  icon: "",
  fallbackIcon: "",
  picture: "",
  lightPicture: "",
  wordmark: "",
  branded: false,
};

const ACTION = { busy: false, playing: false } as unknown as MainAction;

const SHARE = {
  state: { status: "idle" },
  share: () => undefined,
  reset: () => undefined,
} as LogShare;

const NOTHING_READ = {
  stored: null,
  failed: false,
  error: null,
  draft: {
    values: null,
    changed: false,
    saving: false,
    refusal: null,
    flashes: 0,
  },
  retry: () => undefined,
} as unknown as OptionsForm;

function renderPage(form: Partial<OptionsForm>, share = SHARE) {
  return renderWith(
    <OptionsPage
      instance="pack"
      modpack={MODPACK}
      action={ACTION}
      form={{ ...NOTHING_READ, ...form }}
      launcherMb={null}
      share={share}
      gameElsewhere={false}
    />,
  );
}

function Options() {
  const form = useOptionsForm("pack", 0, null);
  return (
    <OptionsPage
      instance="pack"
      modpack={MODPACK}
      action={ACTION}
      form={form}
      launcherMb={null}
      share={SHARE}
      gameElsewhere={false}
    />
  );
}

async function renderOptions(
  stored: InstanceOptions = OPTIONS,
  commands: Commands = {},
) {
  const rendered = renderWith(<Options />, {
    options_get: stored,
    ...commands,
  });
  await screen.findByRole("tablist", {
    name: i18n._(SETTINGS.game.memory.name),
  });
  return rendered;
}

function choiceOf(row: string, choice: "Launcher" | "Custom"): HTMLElement {
  return within(screen.getByRole("tablist", { name: row })).getByRole("tab", {
    name: choice,
  });
}

describe("OptionsPage", () => {
  test("says in the words Rust gave that the options could not be read, and reads them again", async () => {
    const retry = vi.fn();
    const { user } = renderPage({
      failed: true,
      error: { kind: "settings-unreadable", message: "The file is damaged." },
      retry,
    });

    expect(screen.getByRole("alert").textContent).toContain(
      "The file is damaged.",
    );
    expect(
      screen.queryByRole("switch", { name: "Content management" }),
    ).toBeNull();

    await user.click(screen.getByRole("button", { name: "Try again" }));

    expect(retry).toHaveBeenCalledTimes(1);
  });

  test("keeps the folder, repair and removal of the instance next to the problem", () => {
    renderPage({ failed: true, error: new Error("x") });

    expect(screen.getByRole("alert").textContent).toContain(
      "Could not load the options.",
    );
    expect(
      screen.getByRole("button", { name: "Open the game folder" }),
    ).toBeTruthy();
    expect(screen.getByRole("button", { name: "Repair" })).toBeTruthy();
    expect(
      screen.getByRole("button", { name: "Remove instance" }),
    ).toBeTruthy();
  });

  test("a log being shared keeps its button, busy", () => {
    renderPage({}, { ...SHARE, state: { status: "sharing", run: 1 } });

    const share = screen.getByRole("button", { name: "Share the game log" });
    expect(share.getAttribute("aria-busy")).toBe("true");
    expect(share.hasAttribute("disabled")).toBe(true);
  });

  test("shows no problem while the options are being read", () => {
    renderPage({});

    expect(screen.queryByRole("alert")).toBeNull();
    expect(
      screen
        .getByRole("switch", { name: "Content management" })
        .hasAttribute("disabled"),
    ).toBe(true);
  });

  test("names each row that also has a launcher setting as Settings names it", async () => {
    await renderOptions();
    const game = SETTINGS.game;
    const hooks = SETTINGS.hooks;

    for (const { name } of [
      game.memory,
      game.java,
      game.flags,
      game.environment,
      game.windowSize,
      game.fullscreen,
      game.backups,
      game.backupsKept,
      hooks["pre-launch"],
      hooks.wrapper,
      hooks["post-exit"],
    ]) {
      expect(screen.getByRole("tablist", { name: i18n._(name) })).toBeTruthy();
    }
  });

  test("a typed line shows the launcher's text until Custom opens it for the instance's own", async () => {
    const { user } = await renderOptions({
      ...OPTIONS,
      jvm: { ...OPTIONS.jvm, launcherFlags: "-XX:+UseZGC" },
    });
    const line = screen.getByRole<HTMLInputElement>("textbox", {
      name: "Java arguments",
    });
    expect(line.value).toBe("-XX:+UseZGC");
    expect(line.disabled).toBe(true);

    await user.click(choiceOf("Java arguments", "Custom"));

    expect(line.disabled).toBe(false);
    expect(line.value).toBe("");
  });

  test("Save sends a typed line with its switch and nothing else", async () => {
    const { user, backend } = await renderOptions(OPTIONS, {
      options_save: {
        ...OPTIONS,
        jvm: { ...OPTIONS.jvm, extraFlags: "-Xss2m", extraFlagsOn: true },
      },
    });

    await user.click(choiceOf("Java arguments", "Custom"));
    await user.type(
      screen.getByRole("textbox", { name: "Java arguments" }),
      "-Xss2m",
    );
    await user.click(screen.getByRole("button", { name: "Save" }));

    await waitFor(() => expect(backend.argsOf("options_save")).toHaveLength(1));
    const [{ change }] = backend.argsOf("options_save") as {
      change: OptionsChange;
    }[];
    expect(change).toEqual({ extraFlags: "-Xss2m", extraFlagsOn: true });
  });

  test("Launcher on a typed line forgets what was typed and leaves nothing to save", async () => {
    const { user } = await renderOptions();
    const line = screen.getByRole<HTMLInputElement>("textbox", {
      name: "Pre-launch command",
    });

    await user.click(choiceOf("Pre-launch command", "Custom"));
    await user.type(line, "sync.exe pull");
    expect(screen.getByText("Unsaved changes")).toBeTruthy();
    await user.click(choiceOf("Pre-launch command", "Launcher"));

    expect(line.value).toBe("");
    expect(line.disabled).toBe(true);
    expect(
      screen.getByRole("button", { name: "Save" }).closest("[inert]"),
    ).not.toBeNull();
  });

  test("a refused line says why on its own row", async () => {
    const { user } = await renderOptions(OPTIONS, {
      options_save: fails({
        kind: "environment",
        message: "A variable is written as NAME=value.",
      }),
    });

    await user.click(choiceOf("Environment variables", "Custom"));
    const line = screen.getByRole("textbox", { name: "Environment variables" });
    await user.type(line, "broken");
    await user.click(screen.getByRole("button", { name: "Save" }));

    await waitFor(() => expect(line.getAttribute("aria-invalid")).toBe("true"));
    expect(
      screen.getAllByText("A variable is written as NAME=value.").length,
    ).toBeGreaterThan(0);
    expect(
      screen
        .getByRole("textbox", { name: "Java arguments" })
        .getAttribute("aria-invalid"),
    ).toBeNull();
  });

  test("Reset goes back to the launcher's Java, arguments and variables", async () => {
    const { user, backend } = await renderOptions(
      {
        ...OPTIONS,
        jvm: {
          ...OPTIONS.jvm,
          extraFlags: "-Xss2m",
          extraFlagsOn: true,
          environment: "A=1",
          environmentOn: true,
        },
      },
      { options_save: OPTIONS },
    );

    await user.click(
      screen.getByRole("button", { name: i18n._(SETTINGS.game.reset.name) }),
    );
    await user.click(screen.getByRole("button", { name: "Save" }));

    await waitFor(() => expect(backend.argsOf("options_save")).toHaveLength(1));
    const [{ change }] = backend.argsOf("options_save") as {
      change: OptionsChange;
    }[];
    expect(change).toEqual({
      extraFlags: "",
      extraFlagsOn: false,
      environment: "",
      environmentOn: false,
    });
  });
});
