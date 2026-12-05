import { screen } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import { InstanceContext, type InstanceState } from "@/hooks/use-instance";
import type { ModpackSection } from "@/lib/sections";
import { renderWith } from "@/test/render";
import { ModpackPage } from "./modpack-page";

interface Passed {
  instance?: string;
  name?: string;
  managed?: boolean;
  gameElsewhere?: boolean;
  unavailable?: boolean;
  launcherMb?: number | null;
  onOpenSettings?: () => void;
  onOpenScreenshots?: () => void;
}

vi.mock("@/pages/modpack/overview/overview-page", () => ({
  OverviewPage: ({ instance }: Passed) => (
    <section aria-label="Overview section">{`of ${instance}`}</section>
  ),
}));

vi.mock("@/pages/modpack/versions/versions-tab", () => ({
  VersionsTab: () => <section aria-label="Releases of our pack" />,
}));

vi.mock("@/pages/modpack/versions/pack-versions-tab", () => ({
  PackVersionsTab: ({ name, unavailable, onOpenSettings }: Passed) => (
    <section aria-label={`Versions of the pack ${name}`}>
      {unavailable ? "unavailable" : "available"}
      <button type="button" onClick={onOpenSettings}>
        Add a key
      </button>
    </section>
  ),
}));

vi.mock("@/pages/modpack/contents/contents-page", () => ({
  ContentsPage: ({ managed }: Passed) => (
    <section aria-label="Contents section">
      {managed ? "managed" : "listed only"}
    </section>
  ),
}));

vi.mock("@/pages/modpack/saves/saves-page", () => ({
  SavesPage: ({ gameElsewhere }: Passed) => (
    <section aria-label="Saves section">
      {gameElsewhere ? "a game runs elsewhere" : "no game elsewhere"}
    </section>
  ),
}));

vi.mock("@/pages/modpack/screenshots/screenshots-page", () => ({
  ScreenshotsPage: ({ instance }: Passed) => (
    <section aria-label="Screenshots section">{`of ${instance}`}</section>
  ),
}));

vi.mock("@/pages/modpack/schematics/schematics-page", () => ({
  SchematicsPage: ({ onOpenScreenshots }: Passed) => (
    <section aria-label="Schematics section">
      {onOpenScreenshots && (
        <button type="button" onClick={onOpenScreenshots}>
          Open the screenshots
        </button>
      )}
    </section>
  ),
}));

vi.mock("@/pages/modpack/options/options-page", () => ({
  OptionsPage: ({ gameElsewhere, launcherMb }: Passed) => (
    <section aria-label="Options section">
      {`${launcherMb ?? "no"} MB, ${gameElsewhere ? "a game runs elsewhere" : "no game elsewhere"}`}
    </section>
  ),
}));

interface Shown {
  origin?: string;
  curseforge?: string | null;
  packVersions?: object | null;
  contentManagement?: boolean | null;
  playing?: string | null;
  hidden?: string[];
}

function renderPage(page: ModpackSection, shown: Shown = {}) {
  const onOpenKeySettings = vi.fn();
  const onOpenScreenshots = vi.fn();
  const state = {
    instance: {
      id: "pack",
      origin: { source: shown.origin ?? "createrington" },
    },
    modpack: { name: "Createrington" },
    action: {},
    curseforge: shown.curseforge ?? "app",
    packVersions: shown.packVersions ?? null,
    releases: {},
    options: {
      stored:
        shown.contentManagement === null
          ? null
          : { contentManagement: shown.contentManagement ?? false },
    },
    settings: { stored: { memory: { launcherMb: 6144 } } },
    library: { playing: shown.playing ?? null },
    hidden: shown.hidden ?? [],
  } as unknown as InstanceState;
  const rendered = renderWith(
    <InstanceContext.Provider value={state}>
      <ModpackPage
        page={page}
        notice={<p>A notice</p>}
        onOpenKeySettings={onOpenKeySettings}
        onOpenScreenshots={onOpenScreenshots}
      />
    </InstanceContext.Provider>,
  );
  return { ...rendered, onOpenKeySettings, onOpenScreenshots };
}

function section(name: string): HTMLElement {
  return screen.getByRole("region", { name });
}

describe("ModpackPage", () => {
  test("shows the section of the page that is open, for the instance that is open", () => {
    const overview = renderPage("overview");
    expect(section("Overview section").textContent).toBe("of pack");
    overview.unmount();

    renderPage("screenshots");
    expect(section("Screenshots section").textContent).toBe("of pack");
    expect(
      screen.queryByRole("region", { name: "Overview section" }),
    ).toBeNull();
  });

  test("titles the sections that bring no header of their own and keeps the notice with them", () => {
    const versions = renderPage("versions");
    expect(screen.getByRole("heading", { name: "Versions" })).toBeTruthy();
    expect(screen.getByText("A notice")).toBeTruthy();
    versions.unmount();

    renderPage("options");
    expect(screen.getByRole("heading", { name: "Options" })).toBeTruthy();
    expect(section("Options section").textContent).toBe(
      "6144 MB, no game elsewhere",
    );
  });

  test("lists the releases of our own pack and the versions of a pack from a site", () => {
    const ours = renderPage("versions");
    expect(section("Releases of our pack")).toBeTruthy();
    ours.unmount();

    renderPage("versions", { origin: "modrinth", packVersions: {} });
    expect(section("Versions of the pack Createrington").textContent).toContain(
      "available",
    );
    expect(
      screen.queryByRole("region", { name: "Releases of our pack" }),
    ).toBeNull();
  });

  test("holds the versions of a CurseForge pack back only while CurseForge cannot be asked", async () => {
    const asked = renderPage("versions", {
      origin: "curseforge",
      packVersions: {},
    });
    expect(section("Versions of the pack Createrington").textContent).toContain(
      "available",
    );
    asked.unmount();

    const modrinth = renderPage("versions", {
      origin: "modrinth",
      curseforge: "none",
      packVersions: {},
    });
    expect(section("Versions of the pack Createrington").textContent).toContain(
      "available",
    );
    modrinth.unmount();

    const { user, onOpenKeySettings } = renderPage("versions", {
      origin: "curseforge",
      curseforge: "none",
      packVersions: {},
    });
    expect(section("Versions of the pack Createrington").textContent).toContain(
      "unavailable",
    );

    await user.click(screen.getByRole("button", { name: "Add a key" }));

    expect(onOpenKeySettings).toHaveBeenCalledTimes(1);
  });

  test("manages the content only once the options say so", () => {
    const unread = renderPage("contents", { contentManagement: null });
    expect(section("Contents section").textContent).toBe("listed only");
    unread.unmount();

    const off = renderPage("contents", { contentManagement: false });
    expect(section("Contents section").textContent).toBe("listed only");
    off.unmount();

    renderPage("contents", { contentManagement: true });
    expect(section("Contents section").textContent).toBe("managed");
  });

  test("tells a game of another instance from this one's", () => {
    const own = renderPage("saves", { playing: "pack" });
    expect(section("Saves section").textContent).toBe("no game elsewhere");
    own.unmount();

    const other = renderPage("saves", { playing: "another" });
    expect(section("Saves section").textContent).toBe("a game runs elsewhere");
    other.unmount();

    renderPage("options", { playing: "another" });
    expect(section("Options section").textContent).toBe(
      "6144 MB, a game runs elsewhere",
    );
  });

  test("leads from the schematics to the screenshots unless that page is hidden", async () => {
    const hidden = renderPage("schematics", { hidden: ["screenshots"] });
    expect(
      screen.queryByRole("button", { name: "Open the screenshots" }),
    ).toBeNull();
    hidden.unmount();

    const { user, onOpenScreenshots } = renderPage("schematics");
    await user.click(
      screen.getByRole("button", { name: "Open the screenshots" }),
    );

    expect(onOpenScreenshots).toHaveBeenCalledTimes(1);
  });
});
