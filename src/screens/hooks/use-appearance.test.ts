import { afterEach, describe, expect, test, vi } from "vitest";
import { chooseFrame, usesSystemFrameNow } from "@/lib/frame";
import { languageAsked } from "@/lib/language";
import { chooseMotion, isMotionReduced } from "@/lib/motion";
import type { LauncherValues } from "@/lib/settings";
import { chooseTheme, lookNow } from "@/lib/theme";
import { reloadWindowWith } from "@/lib/window";
import { renderHookWith } from "@/test/render";
import { useAppearance } from "./use-appearance";

vi.mock("@/lib/window", async (original) => ({
  ...(await original<typeof import("@/lib/window")>()),
  reloadWindowWith: vi.fn((name: string, value: string) =>
    window.history.replaceState(null, "", `?${name}=${value}`),
  ),
}));

function stored(values: Partial<LauncherValues>): LauncherValues {
  return values as LauncherValues;
}

function start(first: LauncherValues | null) {
  const shown = { stored: first };
  const { rerender } = renderHookWith(() =>
    useAppearance({ stored: shown.stored }),
  );
  return (next: LauncherValues | null) => {
    shown.stored = next;
    rerender();
  };
}

describe("useAppearance", () => {
  afterEach(() => {
    chooseTheme("dark");
    chooseMotion("system");
    chooseFrame(false);
    window.history.replaceState(null, "", window.location.pathname);
    vi.mocked(reloadWindowWith).mockClear();
  });

  test("reloads the window into a language that was picked, and not for the one it shows", () => {
    const change = start(stored({ language: "en" }));
    expect(reloadWindowWith).not.toHaveBeenCalled();

    change(stored({ language: "sk" }));

    expect(languageAsked()).toBe("sk");
    expect(reloadWindowWith).toHaveBeenCalledTimes(1);
  });

  test("keeps the language being translated, whatever the settings say", () => {
    window.history.replaceState(null, "", "?translate=1&language=sk");

    start(stored({ language: "en" }));

    expect(languageAsked()).toBe("sk");
    expect(reloadWindowWith).not.toHaveBeenCalled();
  });

  test("leaves the look as it is until the settings are read", () => {
    chooseTheme("light");
    chooseMotion("on");
    chooseFrame(true);

    start(null);

    expect(lookNow()).toBe("light");
    expect(isMotionReduced()).toBe(true);
    expect(usesSystemFrameNow()).toBe(true);
  });

  test("applies the stored theme, motion and window frame", () => {
    start(
      stored({ theme: "oled", reduceMotion: "on", systemWindowFrame: true }),
    );

    expect(lookNow()).toBe("oled");
    expect(isMotionReduced()).toBe(true);
    expect(usesSystemFrameNow()).toBe(true);
  });

  test("follows each setting when it is saved", () => {
    const save = start(
      stored({ theme: "dark", reduceMotion: "on", systemWindowFrame: true }),
    );

    save(
      stored({ theme: "light", reduceMotion: "off", systemWindowFrame: false }),
    );

    expect(lookNow()).toBe("light");
    expect(isMotionReduced()).toBe(false);
    expect(usesSystemFrameNow()).toBe(false);
  });
});
