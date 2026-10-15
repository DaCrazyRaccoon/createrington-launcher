import type { ReactNode } from "react";
import type { ContentActions } from "../hooks/use-content-actions";
import type { ContentManagement } from "../hooks/use-content-management";
import type { ContentUpdatesByPath } from "../hooks/use-content-updates";
import type { Contents } from "../hooks/use-contents";
import type { LogShare } from "../hooks/use-log-share";
import type { MainAction } from "../hooks/use-main-action";
import type { Memory } from "../hooks/use-memory";
import type { ModpackSection } from "../hooks/use-navigation";
import type { Releases } from "../hooks/use-releases";
import type { Screenshots } from "../hooks/use-screenshots";
import type { Modpack } from "../lib/modpack";
import { ActionBar } from "./ActionBar";
import { ContentsPage } from "./ContentsPage";
import { OptionsPage } from "./OptionsPage";
import { TitledPage } from "./page-frame";
import { ScreenshotsPage } from "./ScreenshotsPage";
import { VersionsTab } from "./VersionsTab";

interface ModpackPageProps {
  instance: string;
  modpack: Modpack;
  page: ModpackSection;
  action: MainAction;
  releases: Releases;
  contents: Contents;
  updates: ContentUpdatesByPath;
  contentActions: ContentActions;
  management: ContentManagement;
  memory: Memory;
  share: LogShare;
  screenshots: Screenshots;
  notice: ReactNode;
  onOpenSettings: () => void;
}

const TITLES: Record<
  Exclude<ModpackSection, "overview" | "contents" | "screenshots">,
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
  contents,
  updates,
  contentActions,
  management,
  memory,
  share,
  screenshots,
  notice,
  onOpenSettings,
}: ModpackPageProps) {
  if (page === "screenshots") {
    return (
      <ScreenshotsPage
        instance={instance}
        screenshots={screenshots}
        notice={notice}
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
        notice={notice}
      />
    );
  }
  if (page === "overview") {
    return (
      <>
        <div className="relative flex min-h-0 flex-1 items-end justify-between gap-6 px-6 pb-5">
          <div className="flex min-w-0 flex-col gap-3.5">
            <img
              src={modpack.wordmark}
              alt={`Minecraft ${modpack.name}`}
              draggable={false}
              className="w-[27vw] max-w-75 min-w-0"
            />
            {!action.working && (
              <p className="text-muted-foreground flex flex-wrap gap-x-2 text-[13px] tabular-nums">
                <span className="text-foreground font-medium">
                  {action.line.title}
                </span>
                {action.line.text}
              </p>
            )}
          </div>
          {notice}
        </div>
        <ActionBar action={action} />
      </>
    );
  }

  return (
    <TitledPage
      header={<h1 className="text-base font-semibold">{TITLES[page]}</h1>}
      notice={notice}
    >
      {page === "versions" ? (
        <VersionsTab action={action} list={releases} />
      ) : (
        <OptionsPage
          instance={instance}
          modpack={modpack}
          action={action}
          management={management}
          memory={memory}
          share={share}
          onOpenSettings={onOpenSettings}
        />
      )}
    </TitledPage>
  );
}
