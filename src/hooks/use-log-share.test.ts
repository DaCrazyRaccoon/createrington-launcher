import { act, waitFor } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import { fails, type Commands } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { useLogShare } from "./use-log-share";

const LINK = "https://mclo.gs/abc123";

function start(commands: Commands = { log_share: LINK }) {
  const shown = { instance: "first", playing: false };
  const rendered = renderHookWith(
    () => useLogShare(shown.instance, shown.playing),
    commands,
  );
  return {
    ...rendered,
    show: (next: Partial<typeof shown>) => {
      Object.assign(shown, next);
      rendered.rerender();
    },
  };
}

async function shared() {
  const rendered = start();
  act(() => rendered.result.current.share());
  await waitFor(() =>
    expect(rendered.result.current.state).toEqual({
      status: "shared",
      url: LINK,
    }),
  );
  return rendered;
}

describe("useLogShare", () => {
  test("shares the game log of the instance that is shown", async () => {
    const { backend, show, result } = await shared();
    expect(backend.argsOf("log_share")).toEqual([{ instance: "first" }]);

    show({ instance: "second" });
    act(() => result.current.share());

    await waitFor(() =>
      expect(backend.argsOf("log_share")).toEqual([
        { instance: "first" },
        { instance: "second" },
      ]),
    );
  });

  test("forgets the address when another instance is shown", async () => {
    const { result, show } = await shared();

    show({ instance: "second" });

    expect(result.current.state).toEqual({ status: "idle" });
  });

  test("forgets the address when the game starts, and keeps it when the game stops", async () => {
    const { result, show } = await shared();

    show({ playing: true });
    expect(result.current.state).toEqual({ status: "idle" });

    act(() => result.current.share());
    await waitFor(() => expect(result.current.state.status).toBe("shared"));

    show({ playing: false });
    expect(result.current.state).toEqual({ status: "shared", url: LINK });
  });

  test("says why the log could not be shared", async () => {
    const { result } = start({
      log_share: fails({ kind: "network", message: "No connection." }),
    });

    act(() => result.current.share());

    await waitFor(() =>
      expect(result.current.state).toEqual({
        status: "failed",
        message: "No connection.",
      }),
    );
  });
});
