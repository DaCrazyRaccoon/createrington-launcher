import { lazy, Suspense } from "react";
import { useDarkTheme } from "@/hooks/use-dark-theme";
import { useInstance } from "@/hooks/use-instance";
import type { Navigation } from "@/hooks/use-navigation";
import type { ImportStarted } from "@/lib/importing";
import type { OpenIntent } from "@/lib/mainAction";
import { pictureOf } from "@/lib/modpack";
import { isSection } from "@/lib/sections";
import type { FeaturedPack } from "@/lib/packs";
import type { SettingsSection } from "@/lib/settingsSearch";
import { loadChunk } from "@/lib/uiLog";
import { PageFrame } from "@/components/page-frame";
import { DownloadsPage } from "@/pages/downloads/DownloadsPage";
import { LibraryPage } from "@/pages/library/LibraryPage";
import { ModpackPage } from "@/pages/modpack/ModpackPage";
import { ServersPage } from "@/pages/servers/ServersPage";
import { MainNotice } from "@/screens/components/MainNotice";

const SkinsPage = lazy(() =>
  loadChunk(() => import("@/pages/skins/SkinsPage")).then((module) => ({
    default: module.SkinsPage,
  })),
);

interface MainPageProps {
  navigation: Navigation;
  onOpenInstance: (id: string, intent: OpenIntent) => Promise<void>;
  onStop: (id: string, name: string) => void;
  onInstallPack: (pack: FeaturedPack) => Promise<void>;
  onImported: (started: ImportStarted) => Promise<void>;
  onJoinElsewhere: (instance: string, server: string) => void;
  onOpenSettings: (section: SettingsSection) => void;
}

export function MainPage({
  navigation,
  onOpenInstance,
  onStop,
  onInstallPack,
  onImported,
  onJoinElsewhere,
  onOpenSettings,
}: MainPageProps) {
  const { instance, modpack, action } = useInstance();
  const dark = useDarkTheme();
  const page = navigation.page;
  const notice = <MainNotice />;

  return (
    <PageFrame
      picture={pictureOf(modpack, dark)}
      dimmed={page !== "overview"}
      view={isSection(page) ? `${instance.id}:${page}` : page}
    >
      {page === "library" ? (
        <LibraryPage
          notice={notice}
          onOpen={(id) => onOpenInstance(id, "open")}
          onRun={(id) => onOpenInstance(id, "run")}
          onStop={onStop}
          onInstallPack={onInstallPack}
          onCreated={(created) => onOpenInstance(created.id, "install")}
          onImported={onImported}
          onOpenSettings={() => onOpenSettings("integrations")}
        />
      ) : page === "downloads" ? (
        <DownloadsPage notice={notice} />
      ) : page === "skins" ? (
        <Suspense fallback={null}>
          <SkinsPage notice={notice} />
        </Suspense>
      ) : page === "servers" ? (
        <ServersPage
          notice={notice}
          onJoin={(of, server) =>
            of === instance.id
              ? action.join(server)
              : onJoinElsewhere(of, server)
          }
        />
      ) : (
        <ModpackPage
          page={page}
          notice={notice}
          onOpenKeySettings={() => onOpenSettings("integrations")}
          onOpenScreenshots={() => navigation.go("screenshots")}
        />
      )}
    </PageFrame>
  );
}
