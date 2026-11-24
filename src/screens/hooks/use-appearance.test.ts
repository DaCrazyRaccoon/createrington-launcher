import { afterEach, describe, expect, test } from "vitest";
import { chooseFrame, usesSystemFrameNow } from "@/lib/frame";
import { chooseMotion, isMotionReduced } from "@/lib/motion";
import type { LauncherValues } from "@/lib/settings";
import { chooseTheme, lookNow } from "@/lib/theme";
import { renderHookWith } from "@/test/render";
import { useAppearance } from "./use-appearance";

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
