import { act } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import type { Instance } from "@/lib/instances";
import { renderHookWith } from "@/test/render";
import { useModpack } from "./use-modpack";

const PUBLISHED = "https://cdn.modrinth.com/fo.png";
const OTHER = "https://cdn.modrinth.com/other.png";

function instance(iconUrl: string | null): Instance {
  return {
    id: "first",
    name: "Fabulously Optimized",
    origin: { source: "modrinth", projectId: "abc", versionId: "def" },
    createdAt: 1_792_764_922,
    project:
      iconUrl === null
        ? null
        : {
            name: "Fabulously Optimized",
            summary: null,
            iconUrl,
            url: "https://modrinth.com/modpack/fabulously-optimized",
          },
  };
}

interface Probe {
  asked: string[];
  onerror: (() => void) | null;
  onload: (() => void) | null;
}

let probes: Probe[] = [];

class FakeImage implements Probe {
  asked: string[] = [];
  onerror: (() => void) | null = null;
  onload: (() => void) | null = null;
  constructor() {
    probes.push(this);
  }
  set src(address: string) {
    this.asked.push(address);
  }
}

function start(first: Instance) {
  const shown = { instance: first };
  const rendered = renderHookWith(() => useModpack(shown.instance));
  return {
    ...rendered,
    show: (next: Instance) => {
      shown.instance = next;
      rendered.rerender();
    },
  };
}

describe("useModpack", () => {
  beforeEach(() => {
    probes = [];
    vi.stubGlobal("Image", FakeImage);
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  test("shows the icon the project publishes and probes whether it loads", () => {
    const { result } = start(instance(PUBLISHED));

    expect(result.current.icon).toBe(PUBLISHED);
    expect(result.current.name).toBe("Fabulously Optimized");
    expect(probes).toHaveLength(1);
    expect(probes[0].asked).toEqual([PUBLISHED]);
  });

  test("falls back to the launcher's own icon when the published one does not load", () => {
    const { result } = start(instance(PUBLISHED));

    act(() => probes[0].onerror?.());

    expect(result.current.icon).toBe(result.current.fallbackIcon);
    expect(result.current.icon).not.toBe(PUBLISHED);
  });

  test("asks for the icon again when the system is back online, and shows it once it loads", () => {
    const { result } = start(instance(PUBLISHED));
    act(() => probes[0].onerror?.());

    act(() => {
      window.dispatchEvent(new Event("online"));
    });
    expect(probes[0].asked).toEqual([PUBLISHED, PUBLISHED]);

    act(() => probes[0].onload?.());
    expect(result.current.icon).toBe(PUBLISHED);
  });

  test("an instance without a published icon shows the launcher's own and probes nothing", () => {
    const { result } = start(instance(null));

    expect(result.current.icon).toBe(result.current.fallbackIcon);
    expect(probes).toHaveLength(0);
  });

  test("a failed icon does not count against the icon of another project", () => {
    const { result, show } = start(instance(PUBLISHED));
    act(() => probes[0].onerror?.());

    show(instance(OTHER));

    expect(result.current.icon).toBe(OTHER);
    expect(probes).toHaveLength(2);
    expect(probes[0].onerror).toBeNull();
    expect(probes[1].asked).toEqual([OTHER]);
  });
});
