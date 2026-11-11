import { lazy, Suspense, useEffect, useRef, useState } from "react";
import { useOptionsForm } from "@/pages/modpack/options/hooks/use-options-form";
import { useCurseforgeAccess } from "@/hooks/use-curseforge-access";
import { useDarkTheme } from "@/hooks/use-dark-theme";
import { useDownloads } from "@/hooks/use-downloads";
import type { LauncherUpdate } from "@/hooks/use-launcher-update";
import { useLibrary } from "@/pages/library/hooks/use-library";
import type { MainAction } from "@/hooks/use-main-action";
import { useModpack } from "@/screens/hooks/use-modpack";
import { useSettingsForm } from "@/pages/settings/hooks/use-settings-form";
import { isSection, useNavigation, type Page } from "@/hooks/use-navigation";
import { usePresencePage } from "@/screens/hooks/use-presence-page";
import type { Session } from "@/hooks/use-session";
import { useSidebar } from "@/screens/hooks/use-sidebar";
import { useAppearance } from "@/screens/hooks/use-appearance";
import { useDraftGuard } from "@/screens/hooks/use-draft-guard";
import { useGamePages } from "@/screens/hooks/use-game-pages";
import { useInstanceAction } from "@/screens/hooks/use-instance-action";
import { useInstanceOpening } from "@/screens/hooks/use-instance-opening";
import { useCrashNotice } from "@/screens/hooks/use-crash-notice";
import { useMainNotices } from "@/screens/hooks/use-main-notices";
import { usePackPages } from "@/screens/hooks/use-pack-pages";
import { useSetAsideNotice } from "@/screens/hooks/use-set-aside-notice";
import {
  usePendingRequests,
  type PendingJoin,
  type PendingRun,
} from "@/screens/hooks/use-pending-requests";
import { useViewSync } from "@/screens/hooks/use-view-sync";
import { isSamePlayer, type Profile } from "@/lib/auth";
import { stopGame } from "@/lib/game";
import type { Instance } from "@/lib/instances";
import type { LauncherInfo } from "@/lib/launcher";
import type { OpenIntent } from "@/lib/mainAction";
import { pictureOf } from "@/lib/modpack";
import { hiddenPages } from "@/lib/settings";
import type { LaunchRequest } from "@/lib/shortcuts";
import { showFailure } from "@/lib/toasts";
import { loadChunk } from "@/lib/uiLog";
import { Downloads } from "@/components/downloads";
import { DownloadsPage } from "@/pages/downloads/DownloadsPage";
import { LibraryPage } from "@/pages/library/LibraryPage";
import { MainNotice } from "@/screens/components/MainNotice";
import { ModpackPage } from "@/pages/modpack/ModpackPage";
import { PageFrame } from "@/components/page-frame";
import { ReleaseNotesDialog } from "@/components/release-notes-dialog";
import { ServersPage } from "@/pages/servers/ServersPage";
import type { SettingsSection } from "@/lib/settingsSearch";
import { Sidebar } from "@/screens/components/sidebar/Sidebar";
import {
  StopGameDialog,
  type StopTarget,
} from "@/screens/components/StopGameDialog";
import { AddAccountDialog } from "@/screens/components/AddAccountDialog";
import { TitleBar } from "@/components/title-bar";

export type { PendingJoin, PendingRun };

const SettingsDialog = lazy(() =>
  loadChunk(() => import("@/pages/settings/SettingsDialog")).then((module) => ({
    default: module.SettingsDialog,
  })),
);

interface MainScreenProps {
  instance: Instance;
  startsInLibrary: boolean;
  profile: Profile;
  session: Session;
  info: LauncherInfo | null;
  update: LauncherUpdate;
  pendingJoin: PendingJoin | null;
  pendingRun: PendingRun | null;
  pendingLaunch: LaunchRequest | null;
  onLaunched: () => void;
  onInstanceRemoved: () => Promise<void>;
  onInstanceDescribed: () => void;
  onReady: (ready: boolean) => void;
  onOpenElsewhere: (instance: string, intent: OpenIntent) => Promise<boolean>;
  onJoinElsewhere: (instance: string, server: string) => void;
  onJoined: () => void;
  onRan: () => void;
}

export function MainScreen({
  instance,
  startsInLibrary,
  profile,
  session,
  info,
  update,
  pendingJoin,
  pendingRun,
  pendingLaunch,
  onLaunched,
  onInstanceRemoved,
  onInstanceDescribed,
  onReady,
  onOpenElsewhere,
  onJoinElsewhere,
  onJoined,
  onRan,
}: MainScreenProps) {
  const modpack = useModpack(instance);
  const latest = useRef<MainAction | null>(null);
  const navigation = useNavigation(startsInLibrary);
  const curseforge = useCurseforgeAccess(profile.membership);
  const action = useInstanceAction({
    instance,
    profile,
    session,
    modpack,
    navigation,
    curseforge,
    latest,
    onInstanceRemoved,
    onInstanceDescribed,
  });
  const settings = useSettingsForm();
  const options = useOptionsForm(instance.id, action.removals, settings.stored);
  const sidebar = useSidebar();
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [settingsLoaded, setSettingsLoaded] = useState(false);
  const [settingsSection, setSettingsSection] =
    useState<SettingsSection>("game");
  if (settingsOpen && !settingsLoaded) setSettingsLoaded(true);
  usePresencePage(
    instance,
    settingsOpen ? "settings" : navigation.page,
    navigation.inLibrary,
  );
  const { releases, packVersions, contents, updates, content, contentActions } =
    usePackPages({
      instance,
      page: navigation.page,
      action,
      stored: settings.stored,
      options,
      onRefused: session.refuse,
    });
  const releaseNotes = useMainNotices({
    instance: instance.id,
    modpack: modpack.name,
    update,
    action,
    latest,
    navigation,
    stored: settings.stored,
    contentUpdates: updates.size,
  });
  useCrashNotice(() => openSettings("troubleshooting"));
  useSetAsideNotice();
  const { servers, screenshots, saves, schematics, schematicsShown, logShare } =
    useGamePages({ instance: instance.id, page: navigation.page, action });
  const downloads = useDownloads(instance.id, modpack.name, action);
  const library = useLibrary(
    instance,
    action,
    downloads.active,
    profile,
    curseforge,
    navigation.page === "library",
  );
  const [stopping, setStopping] = useState<StopTarget | null>(null);
  const hidden: Page[] = [
    ...hiddenPages(settings.stored),
    ...(schematicsShown ? [] : (["schematics"] as const)),
  ];
  const dark = useDarkTheme();
  const downloading = downloads.active.length > 0;
  if (stopping && library.playing !== stopping.id) setStopping(null);

  function openSettings(section?: SettingsSection) {
    if (section) setSettingsSection(section);
    setSettingsOpen(true);
  }

  function closeSettings() {
    if (!settings.draft.holds()) setSettingsOpen(false);
  }

  function stays(): boolean {
    if (settingsOpen && settings.draft.holds()) return true;
    return navigation.page === "options" && options.draft.holds();
  }

  function signOutOf(account: string) {
    const last = session.accounts.every((each) =>
      isSamePlayer(each.uuid, account),
    );
    if (last && stays()) return;
    session.signOut(account);
  }

  function openOptionsOf(id: string) {
    if (settings.draft.holds()) return;
    setSettingsOpen(false);
    if (id === instance.id) {
      navigation.go("options");
      return;
    }
    if (navigation.page === "options" && options.draft.holds()) return;
    onOpenElsewhere(id, "open")
      .then((opened) => {
        if (opened) navigation.go("options");
        else library.refresh();
      })
      .catch(showFailure);
  }

  function stopInstance(id: string) {
    setStopping(null);
    stopGame(id).catch(() => undefined);
  }

  useEffect(() => {
    latest.current = action;
  });
  const { guarded, sidebarAction } = useDraftGuard({
    navigation,
    action,
    stays,
    hidden,
  });
  useAppearance({ stored: settings.stored });
  useViewSync({
    instance: instance.id,
    navigation,
    pageHidden: hidden.includes(navigation.page),
  });
  usePendingRequests({
    instance: instance.id,
    action,
    latest,
    playing: library.playing,
    go: navigation.go,
    pendingJoin,
    pendingRun,
    pendingLaunch,
    onLaunched,
    onReady,
    onJoined,
    onRan,
  });
  const { openInstance, installPack, imported } = useInstanceOpening({
    instance: instance.id,
    navigation,
    action,
    library,
    stays,
    onOpenElsewhere,
  });

  if (!action.ready) return null;

  const notice = (
    <MainNotice
      instance={instance.id}
      action={action}
      share={logShare}
      options={options}
      session={session}
      appReachable={profile.appReachable}
    />
  );

  return (
    <div className="bg-background text-foreground flex h-full flex-col">
      <TitleBar navigation={guarded}>
        <Downloads
          downloads={downloads}
          onShowAll={() => guarded.go("downloads")}
        />
      </TitleBar>
      <div className="flex min-h-0 flex-1">
        <Sidebar
          collapsed={sidebar.collapsed}
          instance={instance.id}
          modpack={modpack}
          action={sidebarAction}
          library={library}
          navigation={guarded}
          update={update}
          profile={profile}
          accounts={session.accounts}
          downloading={downloading}
          version={info?.version ?? null}
          hidden={hidden}
          contentUpdates={updates.size}
          onToggle={sidebar.toggle}
          onOpenInstance={(id) => openInstance(id, "open")}
          onStop={() => setStopping({ id: instance.id, name: modpack.name })}
          onSwitch={session.switchTo}
          onSignOut={() => signOutOf(profile.uuid)}
          onOpenSettings={() => openSettings()}
          onReleaseNotes={
            releaseNotes.notes.length > 0 ? releaseNotes.show : undefined
          }
        />
        <PageFrame
          picture={pictureOf(modpack, dark)}
          dimmed={navigation.page !== "overview"}
          view={
            isSection(navigation.page)
              ? `${instance.id}:${navigation.page}`
              : navigation.page
          }
        >
          {navigation.page === "library" ? (
            <LibraryPage
              library={library}
              membership={profile.membership}
              curseforge={curseforge}
              content={content}
              notice={notice}
              onOpen={(id) => openInstance(id, "open")}
              onRun={(id) => openInstance(id, "run")}
              onStop={(id, name) => setStopping({ id, name })}
              onInstallPack={installPack}
              onCreated={(created) => openInstance(created.id, "install")}
              onImported={imported}
              onOpenSettings={() => openSettings("integrations")}
            />
          ) : navigation.page === "downloads" ? (
            <DownloadsPage downloads={downloads} notice={notice} />
          ) : navigation.page === "servers" ? (
            <ServersPage
              servers={servers}
              action={action}
              notice={notice}
              onJoin={(of, server) =>
                of === instance.id
                  ? action.join(server)
                  : onJoinElsewhere(of, server)
              }
            />
          ) : (
            <ModpackPage
              instance={instance.id}
              modpack={modpack}
              page={navigation.page}
              action={action}
              releases={releases}
              packVersions={packVersions}
              contents={contents}
              updates={updates}
              contentActions={contentActions}
              options={options}
              launcherMb={settings.stored?.memory.launcherMb ?? null}
              share={logShare}
              screenshots={screenshots}
              schematics={schematics}
              saves={saves}
              gameElsewhere={
                library.playing !== null && library.playing !== instance.id
              }
              curseforge={curseforge}
              content={content}
              packSiteUnavailable={
                instance.origin.source === "curseforge" && curseforge === "none"
              }
              notice={notice}
              onOpenKeySettings={() => openSettings("integrations")}
              onOpenScreenshots={
                hidden.includes("screenshots")
                  ? undefined
                  : () => guarded.go("screenshots")
              }
            />
          )}
        </PageFrame>
      </div>
      {settingsLoaded && (
        <Suspense fallback={null}>
          <SettingsDialog
            open={settingsOpen}
            section={settingsSection}
            info={info}
            form={settings}
            profile={profile}
            session={session}
            playing={action.playing}
            busy={library.playing !== null || downloading}
            downloading={downloading}
            onSectionChange={setSettingsSection}
            onOpenOptions={openOptionsOf}
            onSignOut={signOutOf}
            onClose={closeSettings}
          />
        </Suspense>
      )}
      <AddAccountDialog open={session.adding} onCancel={session.cancelAdding} />
      <ReleaseNotesDialog view={releaseNotes} />
      <StopGameDialog
        target={stopping}
        onClose={() => setStopping(null)}
        onConfirm={stopInstance}
      />
    </div>
  );
}
