import type { ReactNode } from "react";
import { i18n } from "@lingui/core";
import { useInstance } from "@/hooks/use-instance";
import { SECTION_LABELS, type ModpackSection } from "@/lib/sections";
import { ContentsPage } from "@/pages/modpack/contents/contents-page";
import { OptionsPage } from "@/pages/modpack/options/options-page";
import { OverviewPage } from "@/pages/modpack/overview/overview-page";
import { TitledPage } from "@/components/page-frame";
import { SavesPage } from "@/pages/modpack/saves/saves-page";
import { SchematicsPage } from "@/pages/modpack/schematics/schematics-page";
import { ScreenshotsPage } from "@/pages/modpack/screenshots/screenshots-page";
import { PackVersionsTab } from "@/pages/modpack/versions/pack-versions-tab";
import { VersionsTab } from "@/pages/modpack/versions/versions-tab";

interface ModpackPageProps {
  page: ModpackSection;
  notice: ReactNode;
  onOpenKeySettings: () => void;
  onOpenScreenshots: () => void;
}

interface TitledSectionProps {
  page: ModpackSection;
  notice: ReactNode;
  children: ReactNode;
}

function TitledSection({ page, notice, children }: TitledSectionProps) {
  return (
    <TitledPage
      header={
        <h1 className="text-base font-semibold">
          {i18n._(SECTION_LABELS[page])}
        </h1>
      }
      notice={notice}
    >
      {children}
    </TitledPage>
  );
}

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

  switch (page) {
    case "overview":
      return (
        <OverviewPage
          instance={instance}
          modpack={modpack}
          action={action}
          notice={notice}
        />
      );
    case "versions":
      return (
        <TitledSection page={page} notice={notice}>
          {state.packVersions ? (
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
          ) : (
            <VersionsTab action={action} list={state.releases} />
          )}
        </TitledSection>
      );
    case "contents":
      return (
        <ContentsPage
          instance={instance}
          contents={state.contents}
          updates={state.updates}
          actions={state.contentActions}
          action={action}
          managed={options.stored?.contentManagement === true}
          notice={notice}
          onOpenSettings={onOpenKeySettings}
        />
      );
    case "saves":
      return (
        <SavesPage
          instance={instance}
          saves={state.saves}
          action={action}
          gameElsewhere={gameElsewhere}
          notice={notice}
        />
      );
    case "screenshots":
      return (
        <ScreenshotsPage
          instance={instance}
          screenshots={state.screenshots}
          notice={notice}
        />
      );
    case "schematics":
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
    case "options":
      return (
        <TitledSection page={page} notice={notice}>
          <OptionsPage
            instance={instance}
            modpack={modpack}
            action={action}
            form={options}
            launcherMb={state.settings.stored?.memory.launcherMb ?? null}
            share={state.share}
            gameElsewhere={gameElsewhere}
          />
        </TitledSection>
      );
  }
}
