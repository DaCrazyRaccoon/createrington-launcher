import { act, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, test, vi } from "vitest";
import type { Pagination } from "@/lib/releases";
import { deferred } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { usePagedList, type PagedListOptions } from "./use-paged-list";

interface Answer {
  names: string[];
  pagination: Pagination;
}

const OPTIONS: PagedListOptions = {
  key: "first",
  active: true,
  round: 0,
  pageSize: 2,
};

function pageOf(page: number, names: string[], total = 5): Answer {
  return {
    names,
    pagination: { page, limit: 2, total, totalPages: Math.ceil(total / 2) },
  };
}

function start(
  load: (page: number) => Promise<Answer>,
  options: Partial<PagedListOptions> = {},
) {
  const given = { options: { ...OPTIONS, ...options } };
  const rendered = renderHookWith(() => usePagedList(load, given.options));
  return {
    ...rendered,
    again(next: Partial<PagedListOptions>) {
      given.options = { ...given.options, ...next };
      rendered.rerender();
    },
  };
}

afterEach(() => {
  vi.restoreAllMocks();
});

describe("usePagedList", () => {
  test("shows loading rows, then the first page", async () => {
    const first = deferred<Answer>();
    const load = vi.fn(() => first.promise);
    const { result } = start(load);

    expect(result.current.loading).toBe(true);
    expect(result.current.loadingRows).toBe(2);
    expect(result.current.answer).toBeNull();

    await act(async () => first.resolve(pageOf(0, ["a", "b"])));

    expect(load).toHaveBeenCalledWith(0);
    expect(result.current.loading).toBe(false);
    expect(result.current.answer?.names).toEqual(["a", "b"]);
    expect(result.current.pagination?.total).toBe(5);
  });

  test("keeps a page it has shown, and asks for one it has not", async () => {
    const load = vi.fn(async (page: number) =>
      pageOf(page, page === 0 ? ["a", "b"] : ["c", "d"]),
    );
    const { result } = start(load);
    await waitFor(() =>
      expect(result.current.answer?.names).toEqual(["a", "b"]),
    );

    act(() => result.current.goTo(1));
    expect(result.current.loading).toBe(true);
    expect(result.current.pagination?.total).toBe(5);
    await waitFor(() =>
      expect(result.current.answer?.names).toEqual(["c", "d"]),
    );

    act(() => result.current.goTo(0));
    expect(result.current.answer?.names).toEqual(["a", "b"]);
    expect(load).toHaveBeenCalledTimes(2);
  });

  test("shows as many loading rows as the last page holds", async () => {
    const third = deferred<Answer>();
    const load = vi.fn((page: number) =>
      page === 2 ? third.promise : Promise.resolve(pageOf(page, ["a", "b"])),
    );
    const { result } = start(load);
    await waitFor(() => expect(result.current.loading).toBe(false));

    act(() => result.current.goTo(2));

    expect(result.current.loadingRows).toBe(1);
  });

  test("asks again for a page that is older than its freshness", async () => {
    const now = vi.spyOn(Date, "now").mockReturnValue(1_000);
    const load = vi.fn(async (page: number) => pageOf(page, ["a", "b"]));
    const { result } = start(load, { freshForMs: 500 });
    await waitFor(() => expect(result.current.loading).toBe(false));
    act(() => result.current.goTo(1));
    await waitFor(() => expect(load).toHaveBeenCalledTimes(2));
    await waitFor(() => expect(result.current.loading).toBe(false));

    now.mockReturnValue(1_400);
    act(() => result.current.goTo(0));
    expect(load).toHaveBeenCalledTimes(2);

    now.mockReturnValue(2_000);
    act(() => result.current.goTo(1));
    await waitFor(() => expect(load).toHaveBeenCalledTimes(3));
  });

  test("keeps the page on screen while a new round loads it again", async () => {
    const again = deferred<Answer>();
    const load = vi
      .fn<(page: number) => Promise<Answer>>()
      .mockResolvedValueOnce(pageOf(0, ["a", "b"]))
      .mockReturnValueOnce(again.promise);
    const { result, again: rerenderWith } = start(load);
    await waitFor(() =>
      expect(result.current.answer?.names).toEqual(["a", "b"]),
    );

    rerenderWith({ round: 1 });

    expect(load).toHaveBeenCalledTimes(2);
    expect(result.current.loading).toBe(false);
    expect(result.current.answer?.names).toEqual(["a", "b"]);

    await act(async () => again.resolve(pageOf(0, ["new", "b"])));
    expect(result.current.answer?.names).toEqual(["new", "b"]);
  });

  test("says that a page failed and when to retry, and asks again on retry", async () => {
    vi.spyOn(Date, "now").mockReturnValue(1_000);
    const onFailure = vi.fn();
    const refused = {
      kind: "http",
      message: "Too many requests",
      retryAfter: 30,
    };
    const load = vi
      .fn<(page: number) => Promise<Answer>>()
      .mockRejectedValueOnce(refused)
      .mockResolvedValue(pageOf(0, ["a", "b"]));
    const { result } = start(load, { onFailure });

    await waitFor(() => expect(result.current.failed).toBe(true));
    expect(result.current.loading).toBe(false);
    expect(result.current.retryAt).toBe(31_000);
    expect(onFailure).toHaveBeenCalledWith(refused);

    act(() => result.current.retry());
    expect(result.current.failed).toBe(false);
    expect(result.current.retryAt).toBeNull();

    await waitFor(() =>
      expect(result.current.answer?.names).toEqual(["a", "b"]),
    );
  });

  test("goes back to the last page when the list got shorter", async () => {
    const load = vi.fn(async (page: number) =>
      page === 2
        ? pageOf(2, [], 4)
        : pageOf(page, page === 0 ? ["a", "b"] : ["c", "d"], 4),
    );
    const { result } = start(load);
    await waitFor(() => expect(result.current.loading).toBe(false));

    act(() => result.current.goTo(2));

    await waitFor(() => expect(result.current.page).toBe(1));
    await waitFor(() =>
      expect(result.current.answer?.names).toEqual(["c", "d"]),
    );
  });

  test("forgets every page and starts at the first one for another key", async () => {
    const other = deferred<Answer>();
    const calls: string[] = [];
    const given = { key: "first" };
    const { result, again } = start((page) => {
      calls.push(`${given.key}:${page}`);
      return given.key === "first"
        ? Promise.resolve(pageOf(page, ["a", "b"]))
        : other.promise;
    });
    await waitFor(() => expect(result.current.loading).toBe(false));
    act(() => result.current.goTo(1));
    await waitFor(() => expect(result.current.loading).toBe(false));

    given.key = "second";
    again({ key: "second" });

    expect(result.current.page).toBe(0);
    expect(result.current.answer).toBeNull();
    expect(result.current.pagination).toBeNull();
    expect(result.current.loading).toBe(true);

    await act(async () => other.resolve(pageOf(0, ["x"], 1)));
    expect(result.current.answer?.names).toEqual(["x"]);
    expect(calls).toEqual(["first:0", "first:1", "second:0"]);
  });

  test("asks nothing while it is not active, and drops a failure it left behind", async () => {
    const first = deferred<Answer>();
    const onFailure = vi.fn();
    const load = vi.fn(() => first.promise);
    const { result, again } = start(load, { active: false, onFailure });
    await act(async () => undefined);
    expect(load).not.toHaveBeenCalled();

    again({ active: true });
    expect(load).toHaveBeenCalledTimes(1);
    again({ active: false });
    await act(async () => {
      first.resolve(Promise.reject(new Error("no")) as never);
    });

    expect(result.current.failed).toBe(false);
    expect(onFailure).not.toHaveBeenCalled();
  });
});
