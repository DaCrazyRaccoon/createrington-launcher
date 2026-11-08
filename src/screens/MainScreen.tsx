import {
  lazy,
  Suspense,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { useContentActions } from "@/pages/modpack/contents/hooks/use-content-actions";
import { useOptionsForm } from "@/pages/modpack/options/hooks/use-options-form";
import { useContentUpdates } from "@/pages/modpack/contents/hooks/use-content-updates";
import { useContents } from "@/pages/modpack/contents/hooks/use-contents";
import { useCurseforgeAccess } from "@/hooks/use-curseforge-access";
import { useDarkTheme } from "@/hooks/use-dark-theme";
import { useDownloads } from "@/hooks/use-downloads";
import type { LauncherUpdate } from "@/hooks/use-launcher-update";
import { useLibrary } from "@/pages/library/hooks/use-library";
import { useLogShare } from "@/hooks/use-log-share";
import { useMainAction, type MainAction } from "@/hooks/use-main-action";
import { useModpack } from "@/screens/hooks/use-modpack";
import { useSettingsForm } from "@/pages/settings/hooks/use-settings-form";
import {
  isSection,
  useNavigation,
  type Navigation,
  type Page,
} from "@/hooks/use-navigation";
import { usePresencePage } from "@/screens/hooks/use-presence-page";
import { useReleaseNotes } from "@/hooks/use-release-notes";
import { usePackVersions } from "@/pages/modpack/versions/hooks/use-pack-versions";
import { useReleases } from "@/pages/modpack/versions/hooks/use-releases";
import { useSaves } from "@/pages/modpack/saves/hooks/use-saves";
import { useSchematics } from "@/pages/modpack/schematics/hooks/use-schematics";
import { useSchematicsShown } from "@/pages/modpack/schematics/hooks/use-schematics-shown";
import { useScreenshots } from "@/pages/modpack/screenshots/hooks/use-screenshots";
import { useServers } from "@/pages/servers/hooks/use-servers";
import type { Session } from "@/hooks/use-session";
import { useSidebar } from "@/screens/hooks/use-sidebar";
import { useUpdateNotices } from "@/screens/hooks/use-update-notices";
import { samePlayer, type Profile } from "@/lib/auth";
import { stopGame } from "@/lib/game";
import { carryImport, type ImportStarted } from "@/lib/importing";
import { onInstanceGone, type Instance } from "@/lib/instances";
import type { LauncherInfo } from "@/lib/launcher";
import { setLastView } from "@/lib/library";
import { asksSite, runsOn, type OpenIntent } from "@/lib/mainAction";
import { pictureOf } from "@/lib/modpack";
import { chooseMotion } from "@/lib/motion";
import { contentPreferences, hiddenPages } from "@/lib/settings";
import { chooseFrame } from "@/lib/frame";
import { chooseTheme } from "@/lib/theme";
import { instanceOfPack, type FeaturedPack } from "@/lib/packs";
import type { LaunchRequest } from "@/lib/shortcuts";
import { onCloseRequested, showWindow } from "@/lib/window";
import { showBackedUp, showFailure, showFinished } from "@/lib/toasts";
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
import { Sidebar } from "@/components/sidebar";
import {
  StopGameDialog,
  type StopTarget,
} from "@/screens/components/StopGameDialog";
import { AddAccountDialog } from "@/screens/components/AddAccountDialog";
import { TitleBar } from "@/components/title-bar";

export interface PendingJoin {
  instance: string;
  server: string;
}

type QuietStage = "starting" | "installing" | "playing";

const SettingsDialog = lazy(() =>
  loadChunk(() => import("@/pages/settings/SettingsDialog")).then((module) => ({
    default: module.SettingsDialog,
  })),
);

const ANOTHER_GAME = {
  kind: "game-running",
  message: "Another instance is being played.",
};

export interface PendingRun {
  instance: string;
  intent: Exclude<OpenIntent, "open">;
}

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
  const staying = useRef<() => boolean>(() => false);
  const quietLaunch = useRef<QuietStage | null>(null);
  const navigation = useNavigation(startsInLibrary);
  const curseforge = useCurseforgeAccess(profile.membership);
  const action = useMainAction(
    instance.id,
    instance.origin.source === "createrington",
    profile.membership,
    asksSite(instance.origin, profile, curseforge),
    session.refuse,
    () => {
      navigation.go("library");
      return onInstanceRemoved();
    },
    (finished) =>
      showFinished(finished, modpack.name, () => {
        const now = latest.current;
        if (now && !now.busy) now.run();
      }),
    (made) => showBackedUp(made, modpack.name),
    onInstanceDescribed,
  );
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
  const sitePack =
    instance.origin.source === "modrinth" ||
    instance.origin.source === "curseforge";
  const releases = useReleases(
    instance.id,
    navigation.page === "versions" && !sitePack,
    action,
    session.refuse,
  );
  const packVersions = usePackVersions(
    instance.id,
    navigation.page === "versions" && sitePack,
    action,
  );
  const contents = useContents(
    instance.id,
    navigation.page === "contents",
    action,
  );
  const updatesOnStart = settings.stored?.contentUpdatesOnStart === true;
  const updates = useContentUpdates(
    instance.id,
    options.stored?.contentManagement === true,
    navigation.page === "contents" || updatesOnStart,
    contents,
    updatesOnStart,
  );
  const content = useMemo(
    () => contentPreferences(settings.stored),
    [settings.stored],
  );
  const contentActions = useContentActions(
    instance.id,
    contents,
    action.joinContent,
  );
  const releaseNotes = useReleaseNotes(
    action.ready,
    settings.stored?.releaseNotesShown,
  );
  useUpdateNotices({
    stored: settings.stored,
    launcher: update,
    instance: instance.id,
    modpack: modpack.name,
    packUpdate:
      action.checked && action.action === "update" && !action.busy
        ? action.latest
        : null,
    contentUpdates: updates.size,
    onContents: navigation.page === "contents",
    onUpdatePack: () => {
      const now = latest.current;
      if (now && !now.busy && now.action === "update") now.run();
    },
    onOpenContents: () => navigation.go("contents"),
  });
  const servers = useServers(
    navigation.page === "servers",
    action.playing,
    action.removals,
  );
  const screenshots = useScreenshots(
    instance.id,
    navigation.page === "screenshots",
    action.playing,
  );
  const saves = useSaves(
    instance.id,
    navigation.page === "saves",
    action.playing,
  );
  const schematics = useSchematics(
    instance.id,
    navigation.page === "schematics",
    action.playing,
  );
  const schematicsShown = useSchematicsShown(instance.id, action.playing);
  const logShare = useLogShare(instance.id, action.playing);
  const downloads = useDownloads(instance.id, modpack.name, action);
  const library = useLibrary(
    instance,
    action,
    downloads.active,
    profile,
    curseforge,
    navigation.page === "library",
  );
  const inLibrary = navigation.inLibrary;
  const go = navigation.go;
  const [stopping, setStopping] = useState<StopTarget | null>(null);
  const hidden: Page[] = [
    ...hiddenPages(settings.stored),
    ...(schematicsShown ? [] : (["schematics"] as const)),
  ];
  const pageHidden = hidden.includes(navigation.page);
  const reduceMotion = settings.stored?.reduceMotion;
  const theme = settings.stored?.theme;
  const systemFrame = settings.stored?.systemWindowFrame;
  const dark = useDarkTheme();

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

  const downloading = downloads.active.length > 0;

  function signOutOf(account: string) {
    const last = session.accounts.every((each) =>
      samePlayer(each.uuid, account),
    );
    if (last && stays()) return;
    session.signOut(account);
  }

  const guarded: Navigation = {
    ...navigation,
    go(page) {
      if (hidden.includes(page)) return;
      if (page === navigation.page || !stays()) navigation.go(page);
    },
    back() {
      if (!stays()) navigation.back();
    },
    forward() {
      if (!stays()) navigation.forward();
    },
  };
  const sidebarAction: MainAction = {
    ...action,
    run() {
      if (!stays()) action.run();
    },
  };
  if (stopping && library.playing !== stopping.id) setStopping(null);

  useEffect(() => {
    latest.current = action;
    staying.current = stays;
  });

  useEffect(() => onCloseRequested(() => staying.current()), []);

  useEffect(() => {
    if (reduceMotion) chooseMotion(reduceMotion);
  }, [reduceMotion]);

  useEffect(() => {
    if (theme) chooseTheme(theme);
  }, [theme]);

  useEffect(() => {
    if (systemFrame !== undefined) chooseFrame(systemFrame);
  }, [systemFrame]);

  useEffect(() => {
    if (pageHidden) go(inLibrary ? "library" : "overview");
  }, [pageHidden, inLibrary, go]);

  useEffect(
    () =>
      onInstanceGone((gone) => {
        if (gone === instance.id && !inLibrary) go("library");
      }),
    [instance.id, inLibrary, go],
  );

  useEffect(() => {
    setLastView(
      inLibrary ? { kind: "library" } : { kind: "instance", id: instance.id },
    ).catch(() => undefined);
  }, [inLibrary, instance.id]);

  const runHere =
    pendingRun?.instance === instance.id &&
    action.settled &&
    action.checked &&
    !action.busy;
  const runsNow =
    runHere && pendingRun !== null && runsOn(pendingRun.intent, action.action);
  useEffect(() => {
    if (!runHere) return;
    onRan();
    if (runsNow) latest.current?.run();
  }, [runHere, runsNow, onRan]);

  function openInstance(id: string, intent: OpenIntent): Promise<void> {
    if (stays()) return Promise.resolve();
    if (id !== instance.id) {
      return onOpenElsewhere(id, intent).then((opened) => {
        if (opened) navigation.go("overview");
        else library.refresh();
      });
    }
    navigation.go("overview");
    if (!action.busy && runsOn(intent, action.action)) action.run();
    return Promise.resolve();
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

  function installPack(pack: FeaturedPack) {
    return instanceOfPack(pack)
      .then((created) => openInstance(created.id, "install"))
      .catch((error: unknown) => {
        library.refresh();
        throw error;
      });
  }

  function imported({ instance: started, installs }: ImportStarted) {
    if (installs) return openInstance(started.id, "install");
    carryImport(started.id).catch(showFailure);
    return openInstance(started.id, "open");
  }

  function stopInstance(id: string) {
    setStopping(null);
    stopGame(id).catch(() => undefined);
  }

  useLayoutEffect(() => {
    if (!action.ready) return;
    onReady(true);
    return () => onReady(false);
  }, [action.ready, onReady]);

  const joinHere =
    pendingJoin?.instance === instance.id && action.settled && !action.busy
      ? pendingJoin.server
      : null;
  useEffect(() => {
    if (joinHere === null) return;
    onJoined();
    latest.current?.join(joinHere);
  }, [joinHere, onJoined]);

  const launchHere =
    pendingLaunch?.instance === instance.id &&
    action.settled &&
    action.checked &&
    (action.playing || !action.busy);
  const launchStarts =
    launchHere && !action.playing && library.playing === null;
  const launchBlocked =
    launchHere && !action.playing && library.playing !== null;
  const launchServer = pendingLaunch?.server ?? null;
  const launchWorld = pendingLaunch?.world ?? null;
  const launchCheckFailed =
    pendingLaunch?.instance === instance.id &&
    action.settled &&
    !action.checked &&
    !action.busy &&
    action.outcome?.kind === "failed";

  useEffect(() => {
    if (!launchCheckFailed) return;
    onLaunched();
    go("overview");
    showWindow().catch(() => undefined);
  }, [launchCheckFailed, onLaunched, go]);

  useEffect(() => {
    const stage = quietLaunch.current;
    if (stage === null) return;
    if (action.playing) {
      quietLaunch.current = "playing";
      return;
    }
    if (action.busy) {
      quietLaunch.current = "installing";
      return;
    }
    quietLaunch.current = null;
    if (stage === "playing" && action.outcome === null) return;
    showWindow().catch(() => undefined);
  });

  useEffect(() => {
    if (!launchHere) return;
    onLaunched();
    go("overview");
    if (launchStarts) {
      quietLaunch.current = "starting";
      latest.current?.launch(launchServer, launchWorld);
    } else if (launchBlocked) {
      showFailure(ANOTHER_GAME);
      showWindow().catch(() => undefined);
    }
  }, [
    launchHere,
    launchStarts,
    launchBlocked,
    launchServer,
    launchWorld,
    onLaunched,
    go,
  ]);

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
              packVersions={sitePack ? packVersions : null}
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
