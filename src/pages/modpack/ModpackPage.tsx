import type { ReactNode } from "react";
import { useInstance } from "@/hooks/use-instance";
import type { ModpackSection } from "@/hooks/use-navigation";
import { ContentsPage } from "@/pages/modpack/contents/ContentsPage";
import { OptionsPage } from "@/pages/modpack/options/OptionsPage";
import { OverviewPage } from "@/pages/modpack/overview/OverviewPage";
import { TitledPage } from "@/components/page-frame";
import { SavesPage } from "@/pages/modpack/saves/SavesPage";
import { SchematicsPage } from "@/pages/modpack/schematics/SchematicsPage";
import { ScreenshotsPage } from "@/pages/modpack/screenshots/ScreenshotsPage";
import { PackVersionsTab } from "@/pages/modpack/versions/PackVersionsTab";
import { VersionsTab } from "@/pages/modpack/versions/VersionsTab";

interface ModpackPageProps {
  page: ModpackSection;
  notice: ReactNode;
  onOpenKeySettings: () => void;
  onOpenScreenshots: () => void;
}

const TITLES: Record<
  Exclude<
    ModpackSection,
    "overview" | "contents" | "screenshots" | "schematics" | "saves"
  >,
  string
> = {
  versions: "Versions",
  options: "Options",
};

export function ModpackPage({
  page,
  notice,
  onOpenKeySettings,
  onOpenScreenshots,
}: ModpackPageProps) {
  const state = useInstance();
  const { modpack, action, options, curseforge, library } = state;
  const instance = state.instance.id;
  const gameElsewhere =
    library.playing !== null && library.playing !== instance;

  if (page === "saves") {
    return (
      <SavesPage
        key={instance}
        instance={instance}
        saves={state.saves}
        action={action}
        gameElsewhere={gameElsewhere}
        notice={notice}
      />
    );
  }
  if (page === "screenshots") {
    return (
      <ScreenshotsPage
        instance={instance}
        screenshots={state.screenshots}
        notice={notice}
      />
    );
  }
  if (page === "schematics") {
    return (
      <SchematicsPage
        instance={instance}
        schematics={state.schematics}
        notice={notice}
        onOpenScreenshots={
          state.hidden.includes("screenshots") ? undefined : onOpenScreenshots
        }
      />
    );
  }
  if (page === "contents") {
    return (
      <ContentsPage
        instance={instance}
        contents={state.contents}
        updates={state.updates}
        actions={state.contentActions}
        action={action}
        managed={options.stored?.contentManagement === true}
        curseforge={curseforge}
        content={state.content}
        notice={notice}
        onOpenSettings={onOpenKeySettings}
      />
    );
  }
  if (page === "overview") {
    return (
      <OverviewPage
        instance={instance}
        modpack={modpack}
        action={action}
        notice={notice}
      />
    );
  }

  return (
    <TitledPage
      header={<h1 className="text-base font-semibold">{TITLES[page]}</h1>}
      notice={notice}
    >
      {page === "versions" && state.packVersions ? (
        <PackVersionsTab
          name={modpack.name}
          action={action}
          list={state.packVersions}
          unavailable={
            state.instance.origin.source === "curseforge" &&
            curseforge === "none"
          }
          onOpenSettings={onOpenKeySettings}
        />
      ) : page === "versions" ? (
        <VersionsTab action={action} list={state.releases} />
      ) : (
        <OptionsPage
          instance={instance}
          modpack={modpack}
          action={action}
          form={options}
          launcherMb={state.settings.stored?.memory.launcherMb ?? null}
          share={state.share}
          gameElsewhere={gameElsewhere}
        />
      )}
    </TitledPage>
  );
}
