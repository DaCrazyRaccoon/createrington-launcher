import type { ReactNode } from "react";
import type { ContentActions } from "@/pages/modpack/contents/hooks/use-content-actions";
import type { OptionsForm } from "@/pages/modpack/options/hooks/use-options-form";
import type { ContentUpdatesByPath } from "@/pages/modpack/contents/hooks/use-content-updates";
import type { Contents } from "@/pages/modpack/contents/hooks/use-contents";
import type { LogShare } from "@/hooks/use-log-share";
import type { MainAction } from "@/hooks/use-main-action";
import type { ModpackSection } from "@/hooks/use-navigation";
import type { PackVersionList } from "@/pages/modpack/versions/hooks/use-pack-versions";
import type { Releases } from "@/pages/modpack/versions/hooks/use-releases";
import type { Saves } from "@/pages/modpack/saves/hooks/use-saves";
import type { Schematics } from "@/pages/modpack/schematics/hooks/use-schematics";
import type { Screenshots } from "@/pages/modpack/screenshots/hooks/use-screenshots";
import type { CurseforgeAccess } from "@/lib/curseforge";
import type { Modpack } from "@/lib/modpack";
import type { ContentPreferences } from "@/lib/settings";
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
  instance: string;
  modpack: Modpack;
  page: ModpackSection;
  action: MainAction;
  releases: Releases;
  packVersions: PackVersionList | null;
  contents: Contents;
  updates: ContentUpdatesByPath;
  contentActions: ContentActions;
  options: OptionsForm;
  launcherMb: number | null;
  share: LogShare;
  screenshots: Screenshots;
  schematics: Schematics;
  saves: Saves;
  gameElsewhere: boolean;
  curseforge: CurseforgeAccess | null;
  content: ContentPreferences;
  packSiteUnavailable: boolean;
  notice: ReactNode;
  onOpenKeySettings: () => void;
  onOpenScreenshots?: () => void;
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
  instance,
  modpack,
  page,
  action,
  releases,
  packVersions,
  contents,
  updates,
  contentActions,
  options,
  launcherMb,
  share,
  screenshots,
  schematics,
  saves,
  gameElsewhere,
  curseforge,
  content,
  packSiteUnavailable,
  notice,
  onOpenKeySettings,
  onOpenScreenshots,
}: ModpackPageProps) {
  if (page === "saves") {
    return (
      <SavesPage
        key={instance}
        instance={instance}
        saves={saves}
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
        screenshots={screenshots}
        notice={notice}
      />
    );
  }
  if (page === "schematics") {
    return (
      <SchematicsPage
        instance={instance}
        schematics={schematics}
        notice={notice}
        onOpenScreenshots={onOpenScreenshots}
      />
    );
  }
  if (page === "contents") {
    return (
      <ContentsPage
        instance={instance}
        contents={contents}
        updates={updates}
        actions={contentActions}
        action={action}
        managed={options.stored?.contentManagement === true}
        curseforge={curseforge}
        content={content}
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
      {page === "versions" && packVersions ? (
        <PackVersionsTab
          name={modpack.name}
          action={action}
          list={packVersions}
          unavailable={packSiteUnavailable}
          onOpenSettings={onOpenKeySettings}
        />
      ) : page === "versions" ? (
        <VersionsTab action={action} list={releases} />
      ) : (
        <OptionsPage
          instance={instance}
          modpack={modpack}
          action={action}
          form={options}
          launcherMb={launcherMb}
          share={share}
          gameElsewhere={gameElsewhere}
        />
      )}
    </TitledPage>
  );
}
