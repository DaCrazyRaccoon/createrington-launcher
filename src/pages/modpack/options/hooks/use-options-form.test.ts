import { act, waitFor } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { InstanceOptions } from "@/lib/settings";
import { deferred, fails, type Args, type Commands } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { useOptionsForm } from "./use-options-form";

const OPTIONS: InstanceOptions = {
  contentManagement: false,
  memory: {
    launcherMb: 6144,
    customMb: null,
    minMb: 2048,
    maxMb: 16384,
    stepMb: 512,
  },
  jvm: {
    java: { kind: "launcher", java: null, problem: null },
    otherJavas: [],
    launcherFlags: "",
    launcherEnvironment: "",
    extraFlags: "",
    extraFlagsOn: false,
    environment: "",
    environmentOn: false,
  },
  hooks: {
    launcherPreLaunch: "",
    launcherWrapper: "",
    launcherPostExit: "",
    preLaunch: "",
    preLaunchOn: false,
    wrapper: "",
    wrapperOn: false,
    postExit: "",
    postExitOn: false,
  },
  window: {
    launcherSize: null,
    launcherFullscreen: false,
    size: null,
    fullscreen: null,
  },
  backups: {
    launcherOn: true,
    launcherKept: { count: 5, min: 1, max: 20 },
    on: null,
    kept: null,
  },
};

const MANAGED: InstanceOptions = { ...OPTIONS, contentManagement: true };

const UNREADABLE = {
  kind: "settings-unreadable",
  message: "Could not read the stored settings.",
};

function start(commands: Commands, instance = "pack") {
  const given = { instance, removals: 0 };
  const rendered = renderHookWith(
    () => useOptionsForm(given.instance, given.removals, null),
    commands,
  );
  return {
    ...rendered,
    open(next: string) {
      given.instance = next;
      rendered.rerender();
    },
    removed() {
      given.removals += 1;
      rendered.rerender();
    },
  };
}

describe("useOptionsForm", () => {
  test("holds the options of the instance once they are read", async () => {
    const { result } = start({ options_get: OPTIONS });

    expect(result.current.stored).toBeNull();
    expect(result.current.failed).toBe(false);

    await waitFor(() => expect(result.current.stored).toEqual(OPTIONS));
    expect(result.current.draft.values?.contentManagement).toBe(false);
  });

  test("says that the read failed and with what, and reads again on retry", async () => {
    const { result, backend } = start({ options_get: fails(UNREADABLE) });

    await waitFor(() => expect(result.current.failed).toBe(true));
    expect(result.current.error).toEqual(UNREADABLE);
    expect(result.current.stored).toBeNull();
    expect(result.current.draft.values).toBeNull();

    backend.answer("options_get", OPTIONS);
    act(() => result.current.retry());

    await waitFor(() => expect(result.current.stored).toEqual(OPTIONS));
    expect(result.current.failed).toBe(false);
  });

  test("shows no options it read earlier once reading them again fails", async () => {
    const { result, backend, removed } = start({ options_get: OPTIONS });
    await waitFor(() => expect(result.current.stored).toEqual(OPTIONS));

    backend.answer("options_get", fails(UNREADABLE));
    removed();

    await waitFor(() => expect(result.current.failed).toBe(true));
    expect(result.current.stored).toBeNull();
  });

  test("forgets the options of the instance that was open before", async () => {
    const { result, open } = start({
      options_get: ({ instance }: Args) =>
        instance === "pack" ? OPTIONS : MANAGED,
    });
    await waitFor(() => expect(result.current.stored).toEqual(OPTIONS));

    open("other");

    expect(result.current.stored).toBeNull();
    await waitFor(() => expect(result.current.stored).toEqual(MANAGED));
  });

  test("holds what a save answered", async () => {
    const { result, backend } = start({
      options_get: OPTIONS,
      options_save: MANAGED,
    });
    await waitFor(() => expect(result.current.stored).toEqual(OPTIONS));

    act(() => result.current.draft.change({ contentManagement: true }));
    act(() => result.current.draft.save());

    await waitFor(() => expect(result.current.stored).toEqual(MANAGED));
    expect(backend.argsOf("options_save")).toEqual([
      expect.objectContaining({
        instance: "pack",
        change: expect.objectContaining({ contentManagement: true }),
      }),
    ]);
    expect(result.current.draft.changed).toBe(false);
  });

  test("drops the answer of a save once another instance is open", async () => {
    const saved = deferred<InstanceOptions>();
    const { result, open } = start({
      options_get: OPTIONS,
      options_save: () => saved.promise,
    });
    await waitFor(() => expect(result.current.stored).toEqual(OPTIONS));
    act(() => result.current.draft.change({ contentManagement: true }));
    act(() => result.current.draft.save());

    open("other");
    await waitFor(() => expect(result.current.stored).toEqual(OPTIONS));
    await act(async () => saved.resolve(MANAGED));

    expect(result.current.stored).toEqual(OPTIONS);
  });
});
