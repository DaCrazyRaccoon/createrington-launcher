import { useEffect, useLayoutEffect, useRef } from "react";
import { useContentActions } from "../hooks/use-content-actions";
import { useContentManagement } from "../hooks/use-content-management";
import { useContentUpdates } from "../hooks/use-content-updates";
import { useContents } from "../hooks/use-contents";
import { useDownloads } from "../hooks/use-downloads";
import type { LauncherUpdate } from "../hooks/use-launcher-update";
import { useLogShare } from "../hooks/use-log-share";
import { useMainAction, type MainAction } from "../hooks/use-main-action";
import { useMemory } from "../hooks/use-memory";
import { useModpack } from "../hooks/use-modpack";
import { useNavigation } from "../hooks/use-navigation";
import { usePresencePage } from "../hooks/use-presence-page";
import { useReleaseNotes } from "../hooks/use-release-notes";
import { useReleases } from "../hooks/use-releases";
import { useScreenshots } from "../hooks/use-screenshots";
import { useServers } from "../hooks/use-servers";
import type { Session } from "../hooks/use-session";
import { useSidebar } from "../hooks/use-sidebar";
import type { Profile } from "../lib/auth";
import type { Instance } from "../lib/instances";
import type { LauncherInfo } from "../lib/launcher";
import { showFinished } from "../lib/toasts";
import { Downloads } from "./Downloads";
import { DownloadsPage } from "./DownloadsPage";
import { MainNotice } from "./MainNotice";
import { ModpackPage } from "./ModpackPage";
import { PageFrame } from "./page-frame";
import { ReleaseNotesDialog } from "./ReleaseNotesDialog";
import { ServersPage } from "./ServersPage";
import { SettingsPage } from "./SettingsPage";
import { Sidebar } from "./Sidebar";
import { TitleBar } from "./TitleBar";
import { Toasts } from "./toasts";

export interface PendingJoin {
  instance: string;
  server: string;
}

interface MainScreenProps {
  instance: Instance;
  profile: Profile;
  session: Session;
  info: LauncherInfo | null;
  update: LauncherUpdate;
  pendingJoin: PendingJoin | null;
  onInstanceGone: () => Promise<Instance | null>;
  onInstanceDescribed: () => void;
  onReady: (ready: boolean) => void;
  onJoinElsewhere: (instance: string, server: string) => void;
  onJoined: () => void;
}

export function MainScreen({
  instance,
  profile,
  session,
  info,
  update,
  pendingJoin,
  onInstanceGone,
  onInstanceDescribed,
  onReady,
  onJoinElsewhere,
  onJoined,
}: MainScreenProps) {
  const modpack = useModpack(instance);
  const latest = useRef<MainAction | null>(null);
  const action = useMainAction(
    instance.id,
    profile.appReachable,
    session.refuse,
    () => onInstanceGone().then((next) => next?.id ?? null),
    (finished) =>
      showFinished(finished, modpack.name, () => {
        const now = latest.current;
        if (now && !now.busy) now.run();
      }),
    onInstanceDescribed,
  );
  const memory = useMemory(instance.id, action.removals);
  const management = useContentManagement(instance.id, action.removals);
  const sidebar = useSidebar();
  const navigation = useNavigation();
  usePresencePage(instance, navigation.page);
  const releases = useReleases(
    instance.id,
    navigation.page === "versions",
    action,
    session.refuse,
  );
  const contents = useContents(
    instance.id,
    navigation.page === "contents",
    action,
  );
  const updates = useContentUpdates(
    instance.id,
    navigation.page === "contents" && management.on === true,
    contents,
  );
  const contentActions = useContentActions(
    instance.id,
    contents,
    action.joinContent,
  );
  const releaseNotes = useReleaseNotes(action.ready);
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
  const logShare = useLogShare(instance.id, action.playing);
  const downloads = useDownloads(instance.id, modpack.name, action);

  useEffect(() => {
    latest.current = action;
  });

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

  if (!action.ready) return null;

  const notice = (
    <MainNotice
      action={action}
      share={logShare}
      session={session}
      appReachable={profile.appReachable}
    />
  );

  return (
    <div className="bg-background text-foreground flex h-full flex-col">
      <TitleBar navigation={navigation}>
        <Downloads
          downloads={downloads}
          packIcon={modpack.icon}
          onShowAll={() => navigation.go("downloads")}
        />
      </TitleBar>
      <div className="flex min-h-0 flex-1">
        <Sidebar
          collapsed={sidebar.collapsed}
          modpack={modpack}
          action={action}
          navigation={navigation}
          update={update}
          profile={profile}
          version={info?.version ?? null}
          onToggle={sidebar.toggle}
          onSignOut={session.signOut}
          onReleaseNotes={
            releaseNotes.notes.length > 0 ? releaseNotes.show : undefined
          }
        />
        <PageFrame
          picture={modpack.picture}
          dimmed={navigation.page !== "overview"}
        >
          {navigation.page === "settings" ? (
            <SettingsPage
              info={info}
              memory={memory}
              playing={action.playing}
              notice={notice}
            />
          ) : navigation.page === "downloads" ? (
            <DownloadsPage
              downloads={downloads}
              packIcon={modpack.icon}
              notice={notice}
            />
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
              contents={contents}
              updates={updates}
              contentActions={contentActions}
              management={management}
              memory={memory}
              share={logShare}
              screenshots={screenshots}
              notice={notice}
              onOpenSettings={() => navigation.go("settings")}
            />
          )}
        </PageFrame>
      </div>
      <ReleaseNotesDialog view={releaseNotes} />
      <Toasts />
    </div>
  );
}
