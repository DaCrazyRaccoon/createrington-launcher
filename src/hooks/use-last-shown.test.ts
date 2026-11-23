import { describe, expect, test } from "vitest";
import { renderHookWith } from "@/test/render";
import { useLastShown } from "./use-last-shown";

function start<T>(value: T, showing?: boolean) {
  const given = { value, showing };
  const rendered = renderHookWith(() =>
    useLastShown(given.value, given.showing),
  );
  return {
    ...rendered,
    now(next: T, nextShowing?: boolean) {
      given.value = next;
      given.showing = nextShowing;
      rendered.rerender();
    },
  };
}

describe("useLastShown", () => {
  test("holds nothing before there was a value", () => {
    const { result } = start<string | null>(null);

    expect(result.current).toBeNull();
  });

  test("answers the value while there is one", () => {
    const { result, now } = start<string | null>("first");
    expect(result.current).toBe("first");

    now("second");

    expect(result.current).toBe("second");
  });

  test("keeps the last value once it is gone", () => {
    const { result, now } = start<string | null>("first");
    now("second");

    now(null);

    expect(result.current).toBe("second");
  });

  test("keeps a zero as a value", () => {
    const { result, now } = start<number | null>(0);

    now(null);

    expect(result.current).toBe(0);
  });

  test("keeps what was there while showing when the caller says when that is", () => {
    const { result, now } = start<string | null>("list", true);

    now(null, false);
    expect(result.current).toBe("list");

    now("other", false);
    expect(result.current).toBe("list");

    now(null, true);
    expect(result.current).toBeNull();
  });
});
