import { act, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import type { ServerRow, ServerStatus } from "@/lib/servers";
import { deferred, fails } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { useServers } from "./use-servers";

const UNREACHABLE = { kind: "io", message: "The list could not be read." };

const UNKNOWN: ServerStatus = {
  state: "unknown",
  online: 0,
  max: 0,
  players: [],
  favicon: null,
  motd: [],
  checkedAt: null,
};
const ONLINE: ServerStatus = {
  ...UNKNOWN,
  state: "online",
  online: 3,
  max: 20,
};

function serverAt(key: string): ServerRow {
  return {
    key,
    name: key,
    address: key,
    icon: null,
    instances: [],
    starred: false,
    status: UNKNOWN,
  };
}

const LISTED = [serverAt("one.example"), serverAt("two.example")];

function start(commands: Record<string, unknown>, removals = { count: 0 }) {
  return renderHookWith(() => useServers(true, false, removals.count), {
    servers_list: LISTED,
    instances_list: [],
    server_check: ONLINE,
    ...commands,
  });
}

async function startChecked(
  commands: Record<string, unknown>,
  removals = { count: 0 },
) {
  const rendered = start(commands, removals);
  await waitFor(() =>
    expect(rendered.backend.argsOf("server_check")).toHaveLength(2),
  );
  await waitFor(() => expect(rendered.result.current.refreshing).toBe(false));
  return rendered;
}

describe("useServers", () => {
  test("lists the servers, then asks each one how it is", async () => {
    const check = deferred<ServerStatus>();
    const { result, backend } = start({ server_check: () => check.promise });

    await waitFor(() => expect(result.current.rows).toEqual(LISTED));
    expect(result.current.failed).toBe(false);
    expect(result.current.refreshing).toBe(true);

    await act(async () => check.resolve(ONLINE));

    expect(result.current.rows?.map((row) => row.status)).toEqual([
      ONLINE,
      ONLINE,
    ]);
    expect(result.current.refreshing).toBe(false);
    expect(backend.argsOf("server_check")).toEqual([
      { key: "one.example" },
      { key: "two.example" },
    ]);
  });

  test("shows a server that does not answer as offline", async () => {
    const { result } = start({ server_check: fails(UNREACHABLE) });

    await waitFor(() =>
      expect(result.current.rows?.map((row) => row.status.state)).toEqual([
        "offline",
        "offline",
      ]),
    );
  });

  test("says that the list failed, and lists once on retry", async () => {
    const { result, backend } = start({ servers_list: fails(UNREACHABLE) });
    await waitFor(() => expect(result.current.failed).toBe(true));
    expect(result.current.rows).toBeNull();

    backend.answer("servers_list", LISTED);
    act(() => result.current.retry());

    expect(result.current.failed).toBe(false);
    await waitFor(() =>
      expect(result.current.rows?.map((row) => row.status)).toEqual([
        ONLINE,
        ONLINE,
      ]),
    );
    expect(backend.argsOf("servers_list")).toHaveLength(2);
  });

  test("lists again when an instance is removed", async () => {
    const removals = { count: 0 };
    const { result, rerender, backend } = await startChecked({}, removals);

    backend.answer("servers_list", [LISTED[0]]);
    removals.count = 1;
    rerender();

    await waitFor(() => expect(result.current.rows).toHaveLength(1));
    expect(backend.argsOf("servers_list")).toHaveLength(2);
  });

  test("drops what a server answers once a newer list is there", async () => {
    const slow = deferred<ServerStatus>();
    const { result, backend } = start({ server_check: () => slow.promise });
    await waitFor(() => expect(backend.argsOf("server_check")).toHaveLength(2));

    backend.answer("server_check", () => new Promise(() => undefined));
    act(() => result.current.retry());
    await waitFor(() => expect(backend.argsOf("server_check")).toHaveLength(4));
    await act(async () => slow.resolve(ONLINE));

    expect(result.current.rows?.map((row) => row.status)).toEqual([
      UNKNOWN,
      UNKNOWN,
    ]);
  });

  test("stars a server at once, and takes the star back when it is refused", async () => {
    const { result, backend } = await startChecked({
      server_star: fails(UNREACHABLE),
    });

    act(() => result.current.star("one.example"));
    expect(result.current.rows?.[0].starred).toBe(true);

    await waitFor(() => expect(result.current.rows?.[0].starred).toBe(false));
    expect(backend.argsOf("server_star")).toEqual([
      { key: "one.example", on: true },
    ]);
  });
});

describe("useServers on its timer", () => {
  async function settleAll() {
    for (let round = 0; round < 5; round++) {
      await act(() => Promise.resolve());
    }
  }

  async function halfAMinuteLater() {
    act(() => vi.advanceTimersByTime(30_000));
    await settleAll();
  }

  beforeEach(() => {
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  test("asks every server again after half a minute, except one whose check is still out", async () => {
    const slow = deferred<ServerStatus>();
    const { backend } = start({
      server_check: ({ key }: { key: string }) =>
        key === "two.example" ? slow.promise : ONLINE,
    });
    const asked = () =>
      backend
        .argsOf("server_check")
        .map((args) => (args as { key: string }).key);
    await settleAll();
    expect(asked()).toEqual(["one.example", "two.example"]);

    await halfAMinuteLater();
    expect(asked().slice(2)).toEqual(["one.example"]);

    await act(async () => slow.resolve(ONLINE));
    await halfAMinuteLater();
    expect(asked().slice(3)).toEqual(["one.example", "two.example"]);
  });
});
