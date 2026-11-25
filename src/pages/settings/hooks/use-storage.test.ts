import { act, waitFor } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { Instance } from "@/lib/instances";
import type { LogsUsage, StorageUsage } from "@/lib/storage";
import { deferred, fails, type Commands } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { useStorage } from "./use-storage";

const PACK: Instance = {
  id: "createrington",
  name: "Createrington",
  origin: { source: "createrington", slug: "createrington" },
  createdAt: 0,
  project: null,
};

const USAGE: StorageUsage = {
  instances: [{ id: "createrington", size: 4_000_000_000 }],
  java: 300_000_000,
  minecraft: 200_000_000,
  loaders: 100_000_000,
  cache: 50_000_000,
  data: 1_000_000,
  total: 4_651_000_000,
  unused: { parts: ["java/17", "neoforge/21.1.200"], freed: 350_000_000 },
};

const TIDY: StorageUsage = { ...USAGE, unused: { parts: [], freed: 0 } };

const LOGS: LogsUsage = { total: 9_000_000, old: 6_000_000 };

const UNREADABLE = { kind: "io", message: "The folder could not be read." };

function start(commands: Commands = {}, open = true) {
  const shown = { open };
  const hook = renderHookWith(() => useStorage(shown.open), {
    instances_list: [PACK],
    storage_usage: USAGE,
    logs_usage: LOGS,
    ...commands,
  });
  return {
    ...hook,
    open() {
      shown.open = true;
      hook.rerender();
    },
  };
}

async function measured(commands: Commands = {}) {
  const hook = start(commands);
  await waitFor(() =>
    expect(hook.backend.argsOf("logs_usage")).toHaveLength(1),
  );
  await waitFor(() => expect(hook.result.current.logs).toEqual(LOGS));
  await waitFor(() => expect(hook.result.current.usage).toEqual(USAGE));
  await waitFor(() => expect(hook.result.current.instances).toEqual([PACK]));
  return hook;
}

describe("useStorage", () => {
  test("measures nothing until Storage is open, then the instances, the storage and the logs", async () => {
    const { result, backend, open } = start({}, false);
    await act(async () => undefined);
    expect(backend.argsOf("storage_usage")).toEqual([]);
    expect(backend.argsOf("logs_usage")).toEqual([]);
    expect(backend.argsOf("instances_list")).toEqual([]);

    open();

    await waitFor(() => expect(result.current.usage).toEqual(USAGE));
    await waitFor(() => expect(result.current.logs).toEqual(LOGS));
    await waitFor(() => expect(result.current.instances).toEqual([PACK]));
    expect(result.current.failed).toBe(false);
  });

  test("shows what was measured last at once when it opens again, until the new answer is in", async () => {
    const first = await measured();
    first.unmount();
    const later = deferred<StorageUsage>();

    const { result } = start({ storage_usage: () => later.promise });

    expect(result.current.usage).toEqual(USAGE);
    expect(result.current.logs).toEqual(LOGS);

    await act(async () => later.resolve(TIDY));

    expect(result.current.usage).toEqual(TIDY);
  });

  test("says that a part could not be measured, keeps the others, and measures again on refresh", async () => {
    const { result, backend } = start({ storage_usage: fails(UNREADABLE) });

    await waitFor(() => expect(result.current.failed).toBe(true));
    await waitFor(() => expect(result.current.logs).toEqual(LOGS));
    expect(result.current.usage).toBeNull();

    backend.answer("storage_usage", USAGE);
    act(() => result.current.refresh());

    await waitFor(() => expect(result.current.usage).toEqual(USAGE));
    expect(result.current.failed).toBe(false);
    expect(backend.argsOf("logs_usage")).toHaveLength(2);
  });

  test("shows the unused game files as gone at once and measures again", async () => {
    const { result, backend } = await measured();
    const again = deferred<StorageUsage>();
    backend.answer("storage_usage", () => again.promise);

    act(() => result.current.unusedGone());

    expect(result.current.usage).toEqual(TIDY);
    await waitFor(() =>
      expect(backend.argsOf("storage_usage")).toHaveLength(2),
    );

    const smaller = { ...TIDY, java: 0, total: 4_301_000_000 };
    await act(async () => again.resolve(smaller));

    expect(result.current.usage).toEqual(smaller);
  });

  test("shows the old logs as gone at once and measures again", async () => {
    const { result, backend } = await measured();
    const again = deferred<LogsUsage>();
    backend.answer("logs_usage", () => again.promise);

    act(() => result.current.oldLogsGone());

    expect(result.current.logs).toEqual({ total: 9_000_000, old: 0 });
    await waitFor(() => expect(backend.argsOf("logs_usage")).toHaveLength(2));

    await act(async () => again.resolve({ total: 3_000_000, old: 0 }));

    expect(result.current.logs).toEqual({ total: 3_000_000, old: 0 });
  });
});
