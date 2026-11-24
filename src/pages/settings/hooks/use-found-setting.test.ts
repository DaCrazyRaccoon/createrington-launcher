import { act, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, test, vi } from "vitest";
import { chooseMotion } from "@/lib/motion";
import { renderHookWith } from "@/test/render";
import { useFoundSetting } from "./use-found-setting";

interface Row {
  scrollIntoView: ReturnType<typeof vi.fn>;
  animate: ReturnType<typeof vi.fn>;
  cancelled: ReturnType<typeof vi.fn>;
}

function rowIn(area: HTMLElement, id: string): Row {
  const row = document.createElement("div");
  row.dataset.setting = id;
  const cancelled = vi.fn();
  const scrollIntoView = vi.fn();
  const animate = vi.fn(() => ({ cancel: cancelled }));
  Object.assign(row, { scrollIntoView, animate });
  area.append(row);
  return { scrollIntoView, animate, cancelled };
}

function mount() {
  const area = document.createElement("div");
  const memory = rowIn(area, "memory");
  const theme = rowIn(area, "theme");
  const { result, unmount } = renderHookWith(() =>
    useFoundSetting({ current: area }),
  );
  return {
    find: (id: string) => act(() => result.current(id)),
    memory,
    theme,
    unmount,
  };
}

afterEach(() => {
  chooseMotion("system");
});

describe("useFoundSetting", () => {
  test("scrolls the row of the found setting to the middle and flashes it", async () => {
    const { find, memory, theme } = mount();

    find("memory");

    await waitFor(() => expect(memory.animate).toHaveBeenCalledTimes(1));
    expect(memory.scrollIntoView).toHaveBeenCalledWith({
      block: "center",
      behavior: "smooth",
    });
    expect(theme.scrollIntoView).not.toHaveBeenCalled();
    expect(theme.animate).not.toHaveBeenCalled();
  });

  test("jumps to the row without a glide when motion is reduced", async () => {
    chooseMotion("on");
    const { find, memory } = mount();

    find("memory");

    await waitFor(() => expect(memory.animate).toHaveBeenCalledTimes(1));
    expect(memory.scrollIntoView).toHaveBeenCalledWith({
      block: "center",
      behavior: "instant",
    });
  });

  test("flashes the same setting again when it is found again, and ends the flash before", async () => {
    const { find, memory } = mount();
    find("memory");
    await waitFor(() => expect(memory.animate).toHaveBeenCalledTimes(1));

    find("memory");

    await waitFor(() => expect(memory.animate).toHaveBeenCalledTimes(2));
    expect(memory.cancelled).toHaveBeenCalledTimes(1);
  });

  test("ends the flash when Settings closes, and leaves a setting without a row alone", async () => {
    const { find, memory, theme, unmount } = mount();

    find("no-such-setting");
    await act(
      () => new Promise<void>((done) => requestAnimationFrame(() => done())),
    );
    expect(memory.animate).not.toHaveBeenCalled();
    expect(theme.animate).not.toHaveBeenCalled();

    find("theme");
    await waitFor(() => expect(theme.animate).toHaveBeenCalledTimes(1));
    unmount();

    expect(theme.cancelled).toHaveBeenCalledTimes(1);
  });
});
