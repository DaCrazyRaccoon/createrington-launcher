import { screen, waitFor, within } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import { InstanceContext, type InstanceState } from "@/hooks/use-instance";
import type { LogShareState } from "@/hooks/use-log-share";
import type { Outcome } from "@/lib/mainAction";
import type { Commands } from "@/test/backend";
import { OPTIONS } from "@/test/options";
import { renderWith } from "@/test/render";
import { MainNotice } from "./MainNotice";

vi.mock("@/components/toasts/show", () => ({ showFailure: vi.fn() }));

const CRASHED: Outcome = { kind: "crashed", code: 1, cause: null };
const FLAG_REFUSED: Outcome = {
  kind: "crashed",
  code: 1,
  cause: { kind: "bad-flag", flag: "-XX:+UseZGX" },
};

interface Setup {
  outcome?: Outcome | null;
  busy?: boolean;
  share?: LogShareState;
  flags?: string;
  appReachable?: boolean;
  retrying?: boolean;
  commands?: Commands;
}

function renderNotice({
  outcome = null,
  busy = false,
  share = { status: "idle" },
  flags = "-XX:+UseZGX",
  appReachable = true,
  retrying = false,
  commands = {},
}: Setup) {
  const calls = {
    repair: vi.fn(),
    retry: vi.fn(),
    share: vi.fn(),
    turnFlagsOff: vi.fn(),
    retryApp: vi.fn(),
  };
  const state = {
    instance: { id: "cogs" },
    action: { outcome, busy, repair: calls.repair, retry: calls.retry },
    share: { state: share, share: calls.share },
    options: {
      stored: { ...OPTIONS, jvm: { ...OPTIONS.jvm, launcherFlags: flags } },
      turnFlagsOff: calls.turnFlagsOff,
    },
    session: { retrying, retryApp: calls.retryApp },
    profile: { appReachable },
  } as unknown as InstanceState;
  const rendered = renderWith(
    <InstanceContext.Provider value={state}>
      <MainNotice />
    </InstanceContext.Provider>,
    commands,
  );
  return { ...rendered, ...calls };
}

function button(name: string): HTMLButtonElement {
  return screen.getByRole<HTMLButtonElement>("button", { name });
}

describe("MainNotice", () => {
  test("says nothing while all is well", () => {
    const { container } = renderNotice({});

    expect(container.textContent).toBe("");
  });

  test("tells of a crash with its exit code and offers the log, its folder and a repair", async () => {
    const { user, backend, share, repair } = renderNotice({
      outcome: CRASHED,
      commands: { logs_open: null },
    });

    const alert = screen.getByRole("alert");
    expect(within(alert).getByText("The game crashed")).toBeTruthy();
    expect(alert.textContent).toContain("Minecraft ended with exit code 1.");
    expect(alert.textContent).toContain("mclo.gs");
    expect(
      screen.queryByRole("button", { name: "Turn off arguments" }),
    ).toBeNull();
    await user.click(button("Share log"));
    await user.click(button("Open the log folder"));
    await user.click(button("Repair"));

    expect(share).toHaveBeenCalledOnce();
    expect(repair).toHaveBeenCalledOnce();
    await waitFor(() => expect(backend.argsOf("logs_open")).toHaveLength(1));
  });

  test("holds Share log while the log is shared and Repair while the instance is busy", () => {
    renderNotice({
      outcome: CRASHED,
      busy: true,
      share: { status: "sharing", run: 1 },
    });

    expect(button("Sharing").disabled).toBe(true);
    expect(button("Repair").disabled).toBe(true);
  });

  test("shows the link of a shared log under the crash", () => {
    renderNotice({
      outcome: CRASHED,
      share: { status: "shared", url: "https://mclo.gs/AbCdEf" },
    });

    expect(button("mclo.gs/AbCdEf")).toBeTruthy();
    expect(button("Copy link")).toBeTruthy();
  });

  test("offers to turn the Java arguments off when Java refused one of them", async () => {
    const { user, turnFlagsOff } = renderNotice({ outcome: FLAG_REFUSED });

    expect(screen.getByRole("alert").textContent).toContain(
      "Java refused the argument -XX:+UseZGX",
    );
    await user.click(button("Turn off arguments"));

    expect(turnFlagsOff).toHaveBeenCalledOnce();
  });

  test("has no arguments to turn off once none are in effect", () => {
    renderNotice({ outcome: FLAG_REFUSED, flags: "" });

    expect(button("Turn off arguments").disabled).toBe(true);
  });

  test("tells of a failed pre-launch command with what it printed and tries again", async () => {
    const { user, retry } = renderNotice({
      outcome: {
        kind: "hook",
        failure: {
          hook: "pre-launch",
          problem: "The command ended with exit code 2.",
          output: "fatal: not a git repository",
        },
      },
    });

    const alert = screen.getByRole("alert");
    expect(
      within(alert).getByText("The pre-launch command failed"),
    ).toBeTruthy();
    expect(alert.textContent).toContain(
      "The command ended with exit code 2. The game was not started.",
    );
    expect(screen.getByText("fatal: not a git repository")).toBeTruthy();
    await user.click(button("Try again"));

    expect(retry).toHaveBeenCalledOnce();
  });

  test("offers no retry for a command that failed after the game had closed", () => {
    renderNotice({
      outcome: {
        kind: "hook",
        failure: { hook: "post-exit", problem: "It timed out.", output: "" },
      },
    });

    expect(screen.getByRole("alert").textContent).toContain(
      "It timed out. The game itself ended as usual.",
    );
    expect(screen.queryByRole("button")).toBeNull();
  });

  test("shows a failed install in its own words and tries again", async () => {
    const { user, retry } = renderNotice({
      outcome: {
        kind: "failed",
        message: "The download was interrupted.",
        retry: "action",
        manual: [],
        retryAt: null,
      },
    });

    expect(screen.getByRole("alert").textContent).toBe(
      "The download was interrupted.",
    );
    await user.click(button("Try again"));

    expect(retry).toHaveBeenCalledOnce();
  });

  test("lists the files to download by hand, each with its page and its folder", async () => {
    const { user, backend } = renderNotice({
      outcome: {
        kind: "failed",
        message: "Some files are blocked.",
        retry: "action",
        manual: [
          {
            name: "optifine.jar",
            pageUrl: "https://www.curseforge.com/optifine",
            folder: "mods",
          },
          { name: "faithful.zip", pageUrl: null, folder: "resourcepacks" },
        ],
        retryAt: null,
      },
      commands: { link_open: null, content_folder_open: null },
    });

    expect(screen.getByText("Some files need a manual download")).toBeTruthy();
    expect(screen.queryByText("Some files are blocked.")).toBeNull();
    expect(button("Open the page of faithful.zip").disabled).toBe(true);
    await user.click(button("Open the page of optifine.jar"));
    await user.click(button("Open the resourcepacks folder"));

    await waitFor(() =>
      expect(backend.argsOf("content_folder_open")).toEqual([
        { instance: "cogs", folder: "resourcepacks" },
      ]),
    );
    expect(backend.argsOf("link_open")).toEqual([
      { url: "https://www.curseforge.com/optifine" },
    ]);
  });

  test("says the app could not be reached and asks it again", async () => {
    const { user, retryApp } = renderNotice({ appReachable: false });

    expect(screen.getByRole("alert").textContent).toBe(
      "Could not reach Createrington",
    );
    await user.click(button("Try again"));

    expect(retryApp).toHaveBeenCalledOnce();
  });

  test("waits while the app is asked again, and puts a crash before the unreachable app", () => {
    const waiting = renderNotice({ appReachable: false, retrying: true });
    expect(button("Trying again").disabled).toBe(true);
    waiting.unmount();

    renderNotice({ appReachable: false, outcome: CRASHED });

    expect(screen.getByText("The game crashed")).toBeTruthy();
    expect(screen.queryByText("Could not reach Createrington")).toBeNull();
  });
});
