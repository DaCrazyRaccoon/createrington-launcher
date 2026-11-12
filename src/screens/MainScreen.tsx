import { useState } from "react";
import { InstanceContext } from "@/hooks/use-instance";
import type { LauncherUpdate } from "@/hooks/use-launcher-update";
import { useNavigation } from "@/hooks/use-navigation";
import type { Session } from "@/hooks/use-session";
import type { Profile } from "@/lib/auth";
import { stopGame } from "@/lib/game";
import type { Instance } from "@/lib/instances";
import type { LauncherInfo } from "@/lib/launcher";
import type { OpenIntent } from "@/lib/mainAction";
import type { LaunchRequest } from "@/lib/shortcuts";
import { Downloads } from "@/components/downloads";
import { ReleaseNotesDialog } from "@/components/release-notes-dialog";
import { TitleBar } from "@/components/title-bar";
import { AddAccountDialog } from "@/screens/components/AddAccountDialog";
import { MainPage } from "@/screens/components/MainPage";
import { MainSettings } from "@/screens/components/MainSettings";
import { Sidebar } from "@/screens/components/sidebar/Sidebar";
import {
  StopGameDialog,
  type StopTarget,
} from "@/screens/components/StopGameDialog";
import { useDraftGuard } from "@/screens/hooks/use-draft-guard";
import { useInstanceOpening } from "@/screens/hooks/use-instance-opening";
import { useInstanceState } from "@/screens/hooks/use-instance-state";
import { useMainNotices } from "@/screens/hooks/use-main-notices";
import {
  usePendingRequests,
  type PendingJoin,
  type PendingRun,
} from "@/screens/hooks/use-pending-requests";
import { useSettingsDialog } from "@/screens/hooks/use-settings-dialog";
import { useViewSync } from "@/screens/hooks/use-view-sync";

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

export function MainScreen(props: MainScreenProps) {
  const { instance, profile, session, update, onOpenElsewhere } = props;
  const navigation = useNavigation(props.startsInLibrary);
  const dialog = useSettingsDialog();
  const state = useInstanceState({ ...props, navigation });
  const { library, hidden } = state;
  const [stopping, setStopping] = useState<StopTarget | null>(null);
  const releaseNotes = useMainNotices({
    state,
    update,
    navigation,
    onDiagnostics: () => dialog.show("troubleshooting"),
  });
  const guard = useDraftGuard({ navigation, state, settingsOpen: dialog.open });
  useViewSync({
    instance,
    navigation,
    pageHidden: hidden.includes(navigation.page),
    settingsOpen: dialog.open,
  });
  usePendingRequests({ ...props, state, go: navigation.go });
  const opening = useInstanceOpening({
    state,
    navigation,
    stays: guard.stays,
    onOpenElsewhere,
    onSettingsLeft: dialog.hide,
  });
  if (stopping && library.playing !== stopping.id) setStopping(null);

  if (!state.action.ready) return null;

  return (
    <InstanceContext value={state}>
      <div className="bg-background text-foreground flex h-full flex-col">
        <TitleBar navigation={guard.navigation}>
          <Downloads
            downloads={state.downloads}
            onShowAll={() => guard.navigation.go("downloads")}
          />
        </TitleBar>
        <div className="flex min-h-0 flex-1">
          <Sidebar
            navigation={guard.navigation}
            update={update}
            version={props.info?.version ?? null}
            onRun={guard.run}
            onOpenInstance={(id) => opening.openInstance(id, "open")}
            onStop={() =>
              setStopping({ id: instance.id, name: state.modpack.name })
            }
            onSignOut={() => guard.signOut(profile.uuid)}
            onOpenSettings={() => dialog.show()}
            onReleaseNotes={
              releaseNotes.notes.length > 0 ? releaseNotes.show : undefined
            }
          />
          <MainPage
            navigation={guard.navigation}
            onOpenInstance={opening.openInstance}
            onStop={(id, name) => setStopping({ id, name })}
            onInstallPack={opening.installPack}
            onImported={opening.imported}
            onJoinElsewhere={props.onJoinElsewhere}
            onOpenSettings={dialog.show}
          />
        </div>
        <MainSettings
          dialog={dialog}
          info={props.info}
          onOpenOptions={opening.openOptions}
          onSignOut={guard.signOut}
        />
        <AddAccountDialog
          open={session.adding}
          onCancel={session.cancelAdding}
        />
        <ReleaseNotesDialog view={releaseNotes} />
        <StopGameDialog
          target={stopping}
          onClose={() => setStopping(null)}
          onConfirm={(id) => {
            setStopping(null);
            stopGame(id).catch(() => undefined);
          }}
        />
      </div>
    </InstanceContext>
  );
}
