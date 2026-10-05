import { useLayoutEffect, useState } from "react";
import type { LauncherUpdate } from "../hooks/use-launcher-update";
import { useLogShare } from "../hooks/use-log-share";
import { useMainAction } from "../hooks/use-main-action";
import { useMemory } from "../hooks/use-memory";
import { useNavigation } from "../hooks/use-navigation";
import { useReleaseNotes } from "../hooks/use-release-notes";
import { useReleases } from "../hooks/use-releases";
import type { Session } from "../hooks/use-session";
import { useSidebar } from "../hooks/use-sidebar";
import type { Profile } from "../lib/auth";
import type { LauncherInfo } from "../lib/launcher";
import { MODPACK } from "../lib/modpack";
import { Downloads } from "./Downloads";
import { MainNotice } from "./MainNotice";
import { ModpackPage } from "./ModpackPage";
import { ReleaseNotesDialog } from "./ReleaseNotesDialog";
import { SettingsSheet } from "./SettingsSheet";
import { Sidebar } from "./Sidebar";
import { TitleBar } from "./TitleBar";

interface MainScreenProps {
  profile: Profile;
  session: Session;
  info: LauncherInfo | null;
  update: LauncherUpdate;
  onReady: (ready: boolean) => void;
}

export function MainScreen({
  profile,
  session,
  info,
  update,
  onReady,
}: MainScreenProps) {
  const action = useMainAction(profile.appReachable, session.refuse);
  const memory = useMemory(action.removals);
  const sidebar = useSidebar();
  const navigation = useNavigation();
  const releases = useReleases(
    navigation.page === "versions",
    action,
    session.refuse,
  );
  const releaseNotes = useReleaseNotes(action.ready);
  const logShare = useLogShare(action.playing);
  const [settingsOpen, setSettingsOpen] = useState(false);

  useLayoutEffect(() => {
    if (!action.ready) return;
    onReady(true);
    return () => onReady(false);
  }, [action.ready, onReady]);

  if (!action.ready) return null;

  return (
    <div className="bg-background text-foreground flex h-full flex-col">
      <TitleBar navigation={navigation}>
        <Downloads modpack={MODPACK} action={action} />
      </TitleBar>
      <div className="flex min-h-0 flex-1">
        <Sidebar
          collapsed={sidebar.collapsed}
          modpack={MODPACK}
          action={action}
          navigation={navigation}
          update={update}
          profile={profile}
          version={info?.version ?? null}
          onToggle={sidebar.toggle}
          onSettings={() => setSettingsOpen(true)}
          onSignOut={session.signOut}
          onReleaseNotes={
            releaseNotes.notes.length > 0 ? releaseNotes.show : undefined
          }
        />
        <ModpackPage
          modpack={MODPACK}
          action={action}
          navigation={navigation}
          releases={releases}
          memory={memory}
          share={logShare}
          notice={
            <MainNotice
              action={action}
              share={logShare}
              session={session}
              appReachable={profile.appReachable}
            />
          }
        />
      </div>
      <SettingsSheet
        open={settingsOpen}
        info={info}
        onOpenChange={setSettingsOpen}
      />
      <ReleaseNotesDialog view={releaseNotes} />
    </div>
  );
}
