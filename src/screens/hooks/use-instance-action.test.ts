import { useEffect, useRef } from "react";
import { act, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, test, vi } from "vitest";
import type { MainAction } from "@/hooks/use-main-action";
import type { Navigation } from "@/hooks/use-navigation";
import type { Session } from "@/hooks/use-session";
import type { Profile } from "@/lib/auth";
import type { InstallStatus, PackState } from "@/lib/install";
import type { Instance } from "@/lib/instances";
import type { Modpack } from "@/lib/modpack";
import { showFinished } from "@/components/toasts/show";
import { deferred, type Args } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { useInstanceAction } from "./use-instance-action";

vi.mock("@/components/toasts/show", () => ({
  showFinished: vi.fn(),
  showBackedUp: vi.fn(),
}));

const IDLE_STATUS: InstallStatus = {
  running: false,
  step: null,
  waiting: null,
  cancellable: false,
  progress: { done: 0, total: 0, filesDone: 0, filesTotal: 0 },
};

const INSTALLED: PackState = {
  action: "play",
  installed: "1.3.4",
  latest: "1.3.4",
  kept: false,
  behind: false,
  game: null,
};

const NOT_INSTALLED: PackState = {
  ...INSTALLED,
  action: "install",
  installed: null,
};

function instanceNamed(id: string): Instance {
  return {
    id,
    name: id,
    origin: { source: "custom" },
    createdAt: 0,
    project: null,
  } as unknown as Instance;
}

function start(open: () => string) {
  const install = deferred<{ replaced: [] }>();
  const states: Record<string, PackState> = {
    first: NOT_INSTALLED,
    second: NOT_INSTALLED,
  };
  const rendered = renderHookWith(
    () => {
      const latest = useRef<MainAction | null>(null);
      const action = useInstanceAction({
        instance: instanceNamed(open()),
        profile: { membership: "member" } as unknown as Profile,
        session: { refuse: () => undefined } as unknown as Session,
        modpack: { name: open() } as unknown as Modpack,
        navigation: { go: () => undefined } as unknown as Navigation,
        curseforge: null,
        latest,
        onInstanceRemoved: () => Promise.resolve(),
        onInstanceDescribed: () => undefined,
      });
      useEffect(() => {
        latest.current = action;
      });
      return action;
    },
    {
      install_status: IDLE_STATUS,
      game_status: false,
      pack_state: ({ instance }: Args) => states[String(instance)],
      install_start: ({ instance }: Args) =>
        instance === "first" ? install.promise : { replaced: [] },
    },
  );
  return { ...rendered, install, states };
}

function installsStartedFor(calls: Args[]): unknown[] {
  return calls.map((call) => call.instance);
}

beforeEach(() => {
  vi.mocked(showFinished).mockReset();
});

describe("useInstanceAction, Play on the toast of a finished install", () => {
  test("runs the instance when it is still the open one", async () => {
    const { result, backend, install, states } = start(() => "first");
    await waitFor(() => expect(result.current.label).toBe("Install"));
    act(() => result.current.run());
    await waitFor(() =>
      expect(backend.argsOf("install_start")).toHaveLength(1),
    );
    states.first = { ...NOT_INSTALLED, installed: "1.3.4" };
    await act(async () => install.resolve({ replaced: [] }));
    await waitFor(() => expect(showFinished).toHaveBeenCalledTimes(1));
    await waitFor(() => expect(result.current.busy).toBe(false));
    const [, name, onPlay] = vi.mocked(showFinished).mock.calls[0];

    act(() => onPlay());

    expect(name).toBe("first");
    await waitFor(() =>
      expect(installsStartedFor(backend.argsOf("install_start"))).toEqual([
        "first",
        "first",
      ]),
    );
  });

  test("does not run the instance that was opened since", async () => {
    let open = "first";
    const { result, rerender, backend, install, states } = start(() => open);
    await waitFor(() => expect(result.current.label).toBe("Install"));
    act(() => result.current.run());
    await waitFor(() =>
      expect(backend.argsOf("install_start")).toHaveLength(1),
    );
    open = "second";
    rerender();
    await waitFor(() => expect(result.current.checked).toBe(true));
    states.first = INSTALLED;
    await act(async () => install.resolve({ replaced: [] }));
    await waitFor(() => expect(showFinished).toHaveBeenCalledTimes(1));
    const [, name, onPlay] = vi.mocked(showFinished).mock.calls[0];

    act(() => onPlay());
    await act(() => new Promise<void>((done) => setTimeout(done, 20)));

    expect(name).toBe("first");
    expect(result.current.busy).toBe(false);
    expect(installsStartedFor(backend.argsOf("install_start"))).toEqual([
      "first",
    ]);
  });
});
