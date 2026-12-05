import { i18n } from "@lingui/core";
import { describe, expect, test, vi } from "vitest";
import { CACHE_HINT, cacheHint, type CacheUsage } from "./troubleshooting";

vi.mock("./invoke", () => ({ invoke: vi.fn() }));

function usage(webviewClearing: boolean): CacheUsage {
  return {
    projects: 1,
    webview: 2,
    leftovers: 3,
    previews: 4,
    total: 10,
    webviewClearing,
  };
}

describe("cacheHint", () => {
  test("says what the cache holds", () => {
    expect(cacheHint(usage(false))).toBe(i18n._(CACHE_HINT));
    expect(cacheHint(null)).toBe(i18n._(CACHE_HINT));
  });

  test("adds that the web cache is cleared at the next start while it waits", () => {
    expect(cacheHint(usage(true))).toBe(
      `${i18n._(CACHE_HINT)}. The web cache is cleared at the next launcher start.`,
    );
    expect(cacheHint(usage(true))).toContain(
      "The web cache is cleared at the next launcher start.",
    );
  });
});
