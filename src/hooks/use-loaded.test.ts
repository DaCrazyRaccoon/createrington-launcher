import { act, waitFor } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import { deferred } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { useLoaded, type LoadedOptions } from "./use-loaded";

function start(
  ask: () => Promise<string[]>,
  options: LoadedOptions<string[]> = {},
) {
  const given = { ask, options };
  const rendered = renderHookWith(() => useLoaded(given.ask, given.options));
  return {
    ...rendered,
    again(next: LoadedOptions<string[]>) {
      given.options = next;
      rendered.rerender();
    },
  };
}

describe("useLoaded", () => {
  test("holds nothing until the answer is there", async () => {
    const answer = deferred<string[]>();
    const { result } = start(() => answer.promise);

    expect(result.current.value).toBeNull();
    expect(result.current.failed).toBe(false);

    await act(async () => answer.resolve(["a"]));

    expect(result.current.value).toEqual(["a"]);
    expect(result.current.failed).toBe(false);
  });

  test("says that it failed and with what, and asks again on retry", async () => {
    const refused = { kind: "disk", message: "The folder could not be read." };
    const ask = vi
      .fn<() => Promise<string[]>>()
      .mockRejectedValueOnce(refused)
      .mockResolvedValue(["a"]);
    const { result } = start(ask);

    expect(result.current.error).toBeNull();
    await waitFor(() => expect(result.current.failed).toBe(true));
    expect(result.current.error).toBe(refused);
    expect(result.current.value).toBeNull();

    act(() => result.current.retry());
    expect(result.current.failed).toBe(false);
    expect(result.current.error).toBeNull();

    await waitFor(() => expect(result.current.value).toEqual(["a"]));
    expect(ask).toHaveBeenCalledTimes(2);
  });

  test("forgets what it holds when the key changes", async () => {
    const second = deferred<string[]>();
    const ask = vi
      .fn<() => Promise<string[]>>()
      .mockResolvedValueOnce(["first"])
      .mockReturnValueOnce(second.promise);
    const { result, again } = start(ask, { key: "first" });
    await waitFor(() => expect(result.current.value).toEqual(["first"]));

    again({ key: "second" });

    expect(result.current.value).toBeNull();
    await act(async () => second.resolve(["second"]));
    expect(result.current.value).toEqual(["second"]);
  });

  test("forgets a failure when the key changes", async () => {
    const second = deferred<string[]>();
    const ask = vi
      .fn<() => Promise<string[]>>()
      .mockRejectedValueOnce(new Error("no"))
      .mockReturnValueOnce(second.promise);
    const { result, again } = start(ask, { key: "first" });
    await waitFor(() => expect(result.current.failed).toBe(true));

    again({ key: "second" });

    expect(result.current.failed).toBe(false);
  });

  test("drops the answer for a key it has left", async () => {
    const first = deferred<string[]>();
    const second = deferred<string[]>();
    const ask = vi
      .fn<() => Promise<string[]>>()
      .mockReturnValueOnce(first.promise)
      .mockReturnValueOnce(second.promise);
    const { result, again } = start(ask, { key: "first" });

    again({ key: "second" });
    await act(async () => second.resolve(["second"]));
    await act(async () => first.resolve(["first"]));

    expect(result.current.value).toEqual(["second"]);
  });

  test("keeps what it holds while it reloads for a changed value", async () => {
    const second = deferred<string[]>();
    const ask = vi
      .fn<() => Promise<string[]>>()
      .mockResolvedValueOnce(["old"])
      .mockReturnValueOnce(second.promise);
    const { result, again } = start(ask, { reloadOn: [1] });
    await waitFor(() => expect(result.current.value).toEqual(["old"]));

    again({ reloadOn: [1] });
    expect(ask).toHaveBeenCalledTimes(1);

    again({ reloadOn: [2] });
    expect(ask).toHaveBeenCalledTimes(2);
    expect(result.current.value).toEqual(["old"]);

    await act(async () => second.resolve(["new"]));
    expect(result.current.value).toEqual(["new"]);
  });

  test("keeps what it holds when a reload fails", async () => {
    const ask = vi
      .fn<() => Promise<string[]>>()
      .mockResolvedValueOnce(["old"])
      .mockRejectedValueOnce(new Error("no"));
    const { result } = start(ask);
    await waitFor(() => expect(result.current.value).toEqual(["old"]));

    act(() => void result.current.reload());

    await waitFor(() => expect(result.current.failed).toBe(true));
    expect(result.current.value).toEqual(["old"]);
  });

  test("asks nothing until it is active, and again each time it becomes active", async () => {
    const ask = vi.fn<() => Promise<string[]>>().mockResolvedValue(["a"]);
    const { result, again } = start(ask, { active: false });
    await act(async () => undefined);
    expect(ask).not.toHaveBeenCalled();

    again({ active: true });
    await waitFor(() => expect(result.current.value).toEqual(["a"]));

    again({ active: false });
    again({ active: true });
    expect(ask).toHaveBeenCalledTimes(2);
  });

  test("drops an answer that arrives after it stopped being active", async () => {
    const answer = deferred<string[]>();
    const { result, again } = start(() => answer.promise);

    again({ active: false });
    await act(async () => answer.resolve(["late"]));

    expect(result.current.value).toBeNull();
  });

  test("settles a reload when its answer is there, not an older one", async () => {
    const first = deferred<string[]>();
    const second = deferred<string[]>();
    const ask = vi
      .fn<() => Promise<string[]>>()
      .mockReturnValueOnce(first.promise)
      .mockReturnValueOnce(second.promise);
    const { result } = start(ask);
    let settled = false;

    act(() => {
      void result.current.reload().then(() => {
        settled = true;
      });
    });
    await act(async () => first.resolve(["first"]));
    expect(settled).toBe(false);
    expect(result.current.value).toBeNull();

    await act(async () => second.resolve(["second"]));
    expect(settled).toBe(true);
    expect(result.current.value).toEqual(["second"]);
  });

  test("does not settle a reload on an answer asked for before it", async () => {
    const first = deferred<string[]>();
    const second = deferred<string[]>();
    const ask = vi
      .fn<() => Promise<string[]>>()
      .mockReturnValueOnce(first.promise)
      .mockReturnValueOnce(second.promise);
    const { result } = start(ask);
    let settled = false;

    const room = globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean };
    room.IS_REACT_ACT_ENVIRONMENT = false;
    void result.current.reload().then(() => {
      settled = true;
    });
    first.resolve(["first"]);
    await first.promise;
    await Promise.resolve();
    room.IS_REACT_ACT_ENVIRONMENT = true;

    expect(ask).toHaveBeenCalledTimes(1);
    await waitFor(() => expect(ask).toHaveBeenCalledTimes(2));
    expect(settled).toBe(false);

    await act(async () => second.resolve(["second"]));
    expect(settled).toBe(true);
    expect(result.current.value).toEqual(["second"]);
  });

  test("settles every reload that waits once the newest answer is there", async () => {
    const first = deferred<string[]>();
    const second = deferred<string[]>();
    const ask = vi
      .fn<() => Promise<string[]>>()
      .mockReturnValueOnce(first.promise)
      .mockReturnValueOnce(second.promise);
    const { result } = start(ask);
    let settled = 0;

    act(() => {
      void result.current.reload().then(() => (settled += 1));
      void result.current.reload().then(() => (settled += 1));
    });
    expect(ask).toHaveBeenCalledTimes(2);

    await act(async () => second.resolve(["second"]));
    expect(settled).toBe(2);
  });

  test("changes what it holds, and nothing while it holds nothing", async () => {
    const answer = deferred<string[]>();
    const { result } = start(() => answer.promise);

    act(() => result.current.change((now) => [...now, "early"]));
    expect(result.current.value).toBeNull();

    await act(async () => answer.resolve(["a", "b"]));
    act(() => result.current.change((now) => now.filter((one) => one !== "a")));

    expect(result.current.value).toEqual(["b"]);
  });

  test("reports each answer it takes, and none it drops", async () => {
    const first = deferred<string[]>();
    const second = deferred<string[]>();
    const ask = vi
      .fn<() => Promise<string[]>>()
      .mockReturnValueOnce(first.promise)
      .mockReturnValueOnce(second.promise);
    const onLoaded = vi.fn();
    const { again } = start(ask, { key: "first", onLoaded });

    again({ key: "second", onLoaded });
    await act(async () => first.resolve(["first"]));
    await act(async () => second.resolve(["second"]));

    expect(onLoaded.mock.calls).toEqual([[["second"]]]);
  });
});
