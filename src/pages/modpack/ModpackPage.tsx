import type { ReactNode } from "react";
import type { ContentActions } from "@/pages/modpack/contents/hooks/use-content-actions";
import type { ContentManagement } from "@/pages/modpack/hooks/use-content-management";
import type { Jvm } from "@/pages/modpack/options/hooks/use-jvm";
import type { ContentUpdatesByPath } from "@/pages/modpack/contents/hooks/use-content-updates";
import type { Contents } from "@/pages/modpack/contents/hooks/use-contents";
import type { LogShare } from "@/hooks/use-log-share";
import type { MainAction } from "@/hooks/use-main-action";
import type { Memory } from "@/hooks/use-memory";
import type { ModpackSection } from "@/hooks/use-navigation";
import type { PackVersionList } from "@/pages/modpack/versions/hooks/use-pack-versions";
import type { Releases } from "@/pages/modpack/versions/hooks/use-releases";
import type { Saves } from "@/pages/modpack/saves/hooks/use-saves";
import type { Schematics } from "@/pages/modpack/schematics/hooks/use-schematics";
import type { Screenshots } from "@/pages/modpack/screenshots/hooks/use-screenshots";
import type { CurseforgeAccess } from "@/lib/curseforge";
import type { Modpack } from "@/lib/modpack";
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
  management: ContentManagement;
  memory: Memory;
  jvm: Jvm;
  share: LogShare;
  screenshots: Screenshots;
  schematics: Schematics;
  saves: Saves;
  gameElsewhere: boolean;
  curseforge: CurseforgeAccess | null;
  packSiteUnavailable: boolean;
  notice: ReactNode;
  onOpenSettings: () => void;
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
  instance,
  modpack,
  page,
  action,
  releases,
  packVersions,
  contents,
  updates,
  contentActions,
  management,
  memory,
  jvm,
  share,
  screenshots,
  schematics,
  saves,
  gameElsewhere,
  curseforge,
  packSiteUnavailable,
  notice,
  onOpenSettings,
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
        managed={management.on === true}
        curseforge={curseforge}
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
          management={management}
          memory={memory}
          jvm={jvm}
          share={share}
          gameElsewhere={gameElsewhere}
          onOpenSettings={onOpenSettings}
        />
      )}
    </TitledPage>
  );
}
