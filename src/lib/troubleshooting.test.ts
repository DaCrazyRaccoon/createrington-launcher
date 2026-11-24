import { describe, expect, test, vi } from "vitest";
import {
  CACHE_HINT,
  cacheHint,
  WEBVIEW_LATER,
  type CacheUsage,
} from "./troubleshooting";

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
    expect(cacheHint(usage(false))).toBe(CACHE_HINT);
    expect(cacheHint(null)).toBe(CACHE_HINT);
  });

  test("adds that the web cache goes at the next start while it waits to be cleared", () => {
    expect(cacheHint(usage(true))).toBe(
      `${CACHE_HINT}. The web cache ${WEBVIEW_LATER}.`,
    );
    expect(cacheHint(usage(true))).toContain(
      "The web cache goes when the launcher starts next.",
    );
  });
});
