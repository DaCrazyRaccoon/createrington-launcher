import { act, waitFor } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import { deferred } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { useShare } from "./use-share";

const LINK = "https://mclo.gs/abc123";

describe("useShare", () => {
  test("is sharing until the address comes back, then holds it", async () => {
    const answer = deferred<string>();
    const { result } = renderHookWith(() => useShare(() => answer.promise));
    expect(result.current.state).toEqual({ status: "idle" });

    act(() => result.current.share());
    expect(result.current.state.status).toBe("sharing");

    await act(async () => answer.resolve(LINK));
    expect(result.current.state).toEqual({ status: "shared", url: LINK });
  });

  test("asks once while a share is on", async () => {
    const answer = deferred<string>();
    const request = vi.fn(() => answer.promise);
    const { result } = renderHookWith(() => useShare(request));

    act(() => result.current.share());
    act(() => result.current.share());

    expect(request).toHaveBeenCalledTimes(1);
    await act(async () => answer.resolve(LINK));
  });

  test("refuses an answer that is not a web address", async () => {
    const { result } = renderHookWith(() =>
      useShare(() => Promise.resolve("javascript:alert(1)")),
    );

    act(() => result.current.share());

    await waitFor(() =>
      expect(result.current.state).toEqual({
        status: "failed",
        message: "The log could not be shared.",
      }),
    );
  });

  test("fails in the launcher's words, and in its own for anything else", async () => {
    const request = vi
      .fn<() => Promise<string>>()
      .mockRejectedValueOnce({ kind: "network", message: "No connection." })
      .mockRejectedValueOnce(new Error("no answer"));
    const { result } = renderHookWith(() => useShare(request));

    act(() => result.current.share());
    await waitFor(() =>
      expect(result.current.state).toEqual({
        status: "failed",
        message: "No connection.",
      }),
    );

    act(() => result.current.share());
    await waitFor(() =>
      expect(result.current.state).toEqual({
        status: "failed",
        message: "The log could not be shared.",
      }),
    );
  });

  test("an answer that comes after a reset is dropped, also when a newer share is on", async () => {
    const first = deferred<string>();
    const second = deferred<string>();
    const request = vi
      .fn<() => Promise<string>>()
      .mockReturnValueOnce(first.promise)
      .mockReturnValueOnce(second.promise);
    const { result } = renderHookWith(() => useShare(request));

    act(() => result.current.share());
    act(() => result.current.reset());
    expect(result.current.state).toEqual({ status: "idle" });

    act(() => result.current.share());
    await act(async () => first.resolve("https://mclo.gs/old"));
    expect(result.current.state.status).toBe("sharing");

    await act(async () => second.resolve(LINK));
    expect(result.current.state).toEqual({ status: "shared", url: LINK });
  });
});
