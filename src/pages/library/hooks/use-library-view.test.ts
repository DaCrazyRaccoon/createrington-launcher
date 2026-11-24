import { act } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import { renderHookWith } from "@/test/render";
import { useLibraryView } from "./use-library-view";

const KEY = "library-view";

beforeEach(() => {
  localStorage.clear();
});

afterEach(() => {
  vi.restoreAllMocks();
});

describe("useLibraryView", () => {
  test("starts on the grid when no view was picked before", () => {
    const { result } = renderHookWith(() => useLibraryView());

    expect(result.current.view).toBe("grid");
  });

  test("keeps the picked view for the next time the library opens", () => {
    const first = renderHookWith(() => useLibraryView());
    act(() => first.result.current.setView("list"));
    expect(first.result.current.view).toBe("list");
    first.unmount();

    const next = renderHookWith(() => useLibraryView());

    expect(next.result.current.view).toBe("list");
  });

  test("falls back to the grid for a stored view it does not know", () => {
    localStorage.setItem(KEY, "tiles");

    const { result } = renderHookWith(() => useLibraryView());

    expect(result.current.view).toBe("grid");
  });

  test("still switches the view when the storage cannot be read or written", () => {
    localStorage.setItem(KEY, "list");
    vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
      throw new Error("denied");
    });
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("denied");
    });

    const { result } = renderHookWith(() => useLibraryView());
    expect(result.current.view).toBe("grid");
    act(() => result.current.setView("list"));

    expect(result.current.view).toBe("list");
  });
});
