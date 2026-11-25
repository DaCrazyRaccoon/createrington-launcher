import { act } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import { NO_NARROWING, type Narrowing } from "@/lib/contents";
import { deferred } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { useResultCount } from "./use-result-count";

const OTHER: Narrowing = { ...NO_NARROWING };

type CountWith = (narrowing: Narrowing) => Promise<number>;

function counting(countWith: CountWith, open = true) {
  const shown = { open, draft: NO_NARROWING, countWith };
  const { result, rerender } = renderHookWith(() =>
    useResultCount(shown.open, shown.draft, shown.countWith),
  );
  return {
    result,
    show(change: Partial<typeof shown>) {
      Object.assign(shown, change);
      rerender();
    },
  };
}

function pass(ms: number) {
  act(() => {
    vi.advanceTimersByTime(ms);
  });
}

async function answered() {
  await act(async () => undefined);
}

describe("useResultCount", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  test("counts once the filters have stood still for 300 ms", async () => {
    const countWith = vi.fn<CountWith>(() => Promise.resolve(42));
    const { result } = counting(countWith);

    pass(299);
    expect(countWith).not.toHaveBeenCalled();
    expect(result.current).toEqual({ total: null, loading: true });

    pass(1);
    await answered();

    expect(countWith).toHaveBeenCalledExactlyOnceWith(NO_NARROWING);
    expect(result.current).toEqual({ total: 42, loading: false });
  });

  test("starts the pause over when the filters change, and is loading again at once", async () => {
    const countWith = vi.fn<CountWith>(() => Promise.resolve(42));
    const { result, show } = counting(countWith);
    pass(300);
    await answered();

    show({ draft: OTHER });
    expect(result.current).toEqual({ total: null, loading: true });
    pass(200);
    show({ draft: { ...OTHER } });
    pass(200);
    expect(countWith).toHaveBeenCalledTimes(1);

    pass(100);
    await answered();

    expect(countWith).toHaveBeenCalledTimes(2);
    expect(result.current).toEqual({ total: 42, loading: false });
  });

  test("drops a count that answers after the filters moved on", async () => {
    const first = deferred<number>();
    const countWith = vi.fn<CountWith>(() => first.promise);
    const { result, show } = counting(countWith);
    pass(300);

    countWith.mockImplementation(() => Promise.resolve(7));
    show({ draft: OTHER });
    first.resolve(99);
    await answered();
    expect(result.current).toEqual({ total: null, loading: true });

    pass(300);
    await answered();

    expect(result.current).toEqual({ total: 7, loading: false });
  });

  test("ends without a total when the site cannot count", async () => {
    const { result } = counting(() => Promise.reject(new Error("offline")));

    pass(300);
    await answered();

    expect(result.current).toEqual({ total: null, loading: false });
  });

  test("asks nothing while the dialog is closed", () => {
    const countWith = vi.fn<CountWith>(() => Promise.resolve(42));
    const { show } = counting(countWith, false);

    pass(1000);
    expect(countWith).not.toHaveBeenCalled();

    show({ open: true });
    pass(300);

    expect(countWith).toHaveBeenCalledOnce();
  });
});
