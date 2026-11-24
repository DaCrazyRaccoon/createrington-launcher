import { act } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import { renderHookWith } from "@/test/render";
import { useNavigation } from "./use-navigation";

function where(startInLibrary: boolean) {
  const { result } = renderHookWith(() => useNavigation(startInLibrary));
  return {
    result,
    go: (...pages: Parameters<typeof result.current.go>[0][]) =>
      pages.forEach((page) => act(() => result.current.go(page))),
  };
}

describe("useNavigation", () => {
  test("starts on the Library or on the overview of the instance, with nowhere to go back to", () => {
    const library = where(true).result;
    expect(library.current.page).toBe("library");
    expect(library.current.inLibrary).toBe(true);
    expect(library.current.canGoBack).toBe(false);
    expect(library.current.canGoForward).toBe(false);

    const instance = where(false).result;
    expect(instance.current.page).toBe("overview");
    expect(instance.current.inLibrary).toBe(false);
  });

  test("a section of the instance leaves the Library, and the Library page enters it", () => {
    const { result, go } = where(true);

    go("contents");
    expect(result.current.page).toBe("contents");
    expect(result.current.inLibrary).toBe(false);

    go("library");
    expect(result.current.inLibrary).toBe(true);
  });

  test("a page beside the sections stays on the side it was opened from", () => {
    const fromLibrary = where(true);
    fromLibrary.go("servers");
    expect(fromLibrary.result.current.inLibrary).toBe(true);

    const fromInstance = where(false);
    fromInstance.go("downloads");
    expect(fromInstance.result.current.inLibrary).toBe(false);
  });

  test("goes back and forward through what was visited", () => {
    const { result, go } = where(false);
    go("versions", "saves");

    act(() => result.current.back());
    expect(result.current.page).toBe("versions");
    expect(result.current.canGoBack).toBe(true);
    expect(result.current.canGoForward).toBe(true);

    act(() => result.current.back());
    expect(result.current.page).toBe("overview");
    expect(result.current.canGoBack).toBe(false);

    act(() => result.current.back());
    expect(result.current.page).toBe("overview");

    act(() => result.current.forward());
    act(() => result.current.forward());
    expect(result.current.page).toBe("saves");
    expect(result.current.canGoForward).toBe(false);
  });

  test("going to the page that is shown adds no step", () => {
    const { result, go } = where(false);

    go("overview");
    expect(result.current.canGoBack).toBe(false);

    go("versions", "versions");
    act(() => result.current.back());
    expect(result.current.page).toBe("overview");
  });

  test("the same page on the other side is a step of its own", () => {
    const { result, go } = where(true);
    go("servers", "overview", "servers");

    expect(result.current.inLibrary).toBe(false);
    act(() => result.current.back());
    act(() => result.current.back());
    expect(result.current.page).toBe("servers");
    expect(result.current.inLibrary).toBe(true);
  });

  test("a new page after going back drops the way forward", () => {
    const { result, go } = where(false);
    go("versions", "saves");
    act(() => result.current.back());

    go("options");

    expect(result.current.canGoForward).toBe(false);
    act(() => result.current.back());
    expect(result.current.page).toBe("versions");
  });

  test("going back restores the side a step was on", () => {
    const { result, go } = where(true);
    go("overview");

    act(() => result.current.back());

    expect(result.current.page).toBe("library");
    expect(result.current.inLibrary).toBe(true);
  });
});
