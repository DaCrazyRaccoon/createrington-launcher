import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import { lookOf } from "./theme";

type ThemeModule = typeof import("./theme");

interface FakeSystem {
  matches: boolean;
  addEventListener: (type: string, listener: () => void) => void;
  turn: (dark: boolean) => void;
}

function systemThat(prefersDark: boolean): FakeSystem {
  const listeners: (() => void)[] = [];
  const system: FakeSystem = {
    matches: prefersDark,
    addEventListener: (_, listener) => listeners.push(listener),
    turn(dark) {
      system.matches = dark;
      listeners.forEach((listener) => listener());
    },
  };
  return system;
}

describe("lookOf", () => {
  test("names the look of each choice", () => {
    expect(lookOf("dark", false)).toBe("dark");
    expect(lookOf("oled", false)).toBe("oled");
    expect(lookOf("light", true)).toBe("light");
  });

  test("never follows the system into OLED", () => {
    expect(lookOf("system", true)).toBe("dark");
    expect(lookOf("system", false)).toBe("light");
  });
});

describe("the look of the window", () => {
  let theme: ThemeModule;
  let dataset: { themeChoice?: string };

  function follow(system: FakeSystem) {
    vi.stubGlobal("window", { matchMedia: () => system });
    theme.followSystemTheme();
  }

  beforeEach(async () => {
    dataset = {};
    vi.stubGlobal("document", {
      documentElement: {
        dataset,
        classList: { toggle: () => undefined },
      },
    });
    vi.resetModules();
    theme = await import("./theme");
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  test("is dark until a theme is chosen", () => {
    expect(theme.lookNow()).toBe("dark");
    expect(theme.isDarkNow()).toBe(true);
  });

  test("a chosen theme changes the look and tells the listeners", () => {
    const told = vi.fn();
    theme.onThemeChange(told);

    theme.chooseTheme("light");
    expect(theme.lookNow()).toBe("light");
    expect(theme.isDarkNow()).toBe(false);
    expect(told).toHaveBeenCalledTimes(1);

    theme.chooseTheme("oled");
    expect(theme.lookNow()).toBe("oled");
    expect(theme.isDarkNow()).toBe(true);
    expect(told).toHaveBeenCalledTimes(2);
  });

  test("choosing a theme that looks the same tells nobody", () => {
    const told = vi.fn();
    theme.onThemeChange(told);

    theme.chooseTheme("dark");
    theme.chooseTheme("system");

    expect(told).not.toHaveBeenCalled();
    expect(theme.lookNow()).toBe("dark");
  });

  test("starts from the choice the page was opened with", () => {
    dataset.themeChoice = "light";

    follow(systemThat(true));

    expect(theme.lookNow()).toBe("light");
  });

  test("ignores a choice on the page that is no theme", () => {
    dataset.themeChoice = "sepia";

    follow(systemThat(false));

    expect(theme.lookNow()).toBe("dark");
  });

  test("the system choice follows the system as it turns light and dark", () => {
    const system = systemThat(false);
    const told = vi.fn();
    dataset.themeChoice = "system";
    follow(system);
    theme.onThemeChange(told);
    expect(theme.lookNow()).toBe("light");

    system.turn(true);
    expect(theme.lookNow()).toBe("dark");
    expect(told).toHaveBeenCalledTimes(1);

    system.turn(false);
    expect(theme.lookNow()).toBe("light");
    expect(told).toHaveBeenCalledTimes(2);
  });

  test("a chosen look stays when the system turns", () => {
    const system = systemThat(true);
    follow(system);
    theme.chooseTheme("light");

    system.turn(false);
    system.turn(true);

    expect(theme.lookNow()).toBe("light");
  });

  test("a listener that let go hears nothing more", () => {
    const told = vi.fn();
    theme.onThemeChange(told)();

    theme.chooseTheme("light");

    expect(told).not.toHaveBeenCalled();
  });
});
