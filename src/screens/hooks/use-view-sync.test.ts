import { act, waitFor } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { Navigation, Page } from "@/hooks/use-navigation";
import { openInstanceFolder, type Instance } from "@/lib/instances";
import { fails, type Commands } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { useViewSync } from "./use-view-sync";

const FIRST: Instance = {
  id: "first",
  name: "First",
  origin: { source: "createrington", slug: "first" },
  createdAt: 1_792_764_922,
  project: null,
};

const GONE = {
  kind: "unknown-instance",
  message: "There is no such instance.",
};

interface Shown {
  page: Page;
  inLibrary: boolean;
  pageHidden: boolean;
  settingsOpen: boolean;
}

function start(first: Partial<Shown> = {}, commands: Commands = {}) {
  const go = vi.fn();
  const shown: Shown = {
    page: "overview",
    inLibrary: false,
    pageHidden: false,
    settingsOpen: false,
    ...first,
  };
  const rendered = renderHookWith(
    () =>
      useViewSync({
        instance: FIRST,
        navigation: {
          page: shown.page,
          inLibrary: shown.inLibrary,
          go,
        } as unknown as Navigation,
        pageHidden: shown.pageHidden,
        settingsOpen: shown.settingsOpen,
      }),
    {
      presence_page: null,
      presence_leave: null,
      view_last_set: null,
      ...commands,
    },
  );
  return {
    ...rendered,
    go,
    show: (next: Partial<Shown>) => {
      Object.assign(shown, next);
      rendered.rerender();
    },
  };
}

async function gone(instance: string) {
  await act(() => openInstanceFolder(instance).catch(() => undefined));
}

describe("useViewSync", () => {
  test("stores the instance or the Library as the view to open on next time", async () => {
    const { backend, show } = start();
    await waitFor(() =>
      expect(backend.argsOf("view_last_set")).toEqual([
        { view: { kind: "instance", id: "first" } },
      ]),
    );

    show({ page: "saves" });
    expect(backend.argsOf("view_last_set")).toHaveLength(1);

    show({ page: "library", inLibrary: true });
    await waitFor(() =>
      expect(backend.argsOf("view_last_set")[1]).toEqual({
        view: { kind: "library" },
      }),
    );
  });

  test("leaves a page that became hidden for the overview, or for the Library when it was opened from there", () => {
    const inInstance = start({ page: "schematics" });
    expect(inInstance.go).not.toHaveBeenCalled();
    inInstance.show({ pageHidden: true });
    expect(inInstance.go).toHaveBeenCalledWith("overview");
    inInstance.unmount();

    const inLibrary = start({
      page: "servers",
      inLibrary: true,
      pageHidden: true,
    });
    expect(inLibrary.go).toHaveBeenCalledWith("library");
  });

  test("goes to the Library when the shown instance turns out to be gone", async () => {
    const { go } = start({}, { instance_folder_open: fails(GONE) });

    await gone("first");

    expect(go).toHaveBeenCalledWith("library");
  });

  test("stays where it is when another instance is gone, or when the Library is already shown", async () => {
    const elsewhere = start({}, { instance_folder_open: fails(GONE) });
    await gone("second");
    expect(elsewhere.go).not.toHaveBeenCalled();
    elsewhere.unmount();

    const inLibrary = start(
      { page: "library", inLibrary: true },
      { instance_folder_open: fails(GONE) },
    );
    await gone("first");
    expect(inLibrary.go).not.toHaveBeenCalled();
  });

  test("reports Settings as the page while its dialog is open over another page", async () => {
    const { backend, show } = start({ page: "saves" });
    await waitFor(() =>
      expect(backend.argsOf("presence_page")).toEqual([
        { instance: "first", page: "saves" },
      ]),
    );

    show({ settingsOpen: true });

    await waitFor(() =>
      expect(backend.argsOf("presence_page")[1]).toEqual({
        instance: "first",
        page: "settings",
      }),
    );
  });
});
