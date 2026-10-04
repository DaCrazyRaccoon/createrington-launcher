import { useState } from "react";
import type { LauncherUpdate } from "../hooks/use-launcher-update";
import { useMainAction } from "../hooks/use-main-action";
import { useMemory } from "../hooks/use-memory";
import { useNavigation } from "../hooks/use-navigation";
import type { Session } from "../hooks/use-session";
import { useSidebar } from "../hooks/use-sidebar";
import type { Profile } from "../lib/auth";
import type { LauncherInfo } from "../lib/launcher";
import { MODPACK } from "../lib/modpack";
import { Gate, GateLine } from "./Gate";
import { MainNotice } from "./MainNotice";
import { ModpackPage } from "./ModpackPage";
import { SettingsSheet } from "./SettingsSheet";
import { Sidebar } from "./Sidebar";
import { TitleBar } from "./TitleBar";

interface MainScreenProps {
  profile: Profile;
  session: Session;
  info: LauncherInfo | null;
  update: LauncherUpdate;
}

export function MainScreen({
  profile,
  session,
  info,
  update,
}: MainScreenProps) {
  const action = useMainAction(session.refuse);
  const memory = useMemory();
  const sidebar = useSidebar();
  const navigation = useNavigation();
  const [settingsOpen, setSettingsOpen] = useState(false);

  if (!action.ready) {
    return (
      <Gate info={info} update={update}>
        <GateLine>Checking the modpack</GateLine>
      </Gate>
    );
  }

  return (
    <div className="bg-background text-foreground flex h-full flex-col">
      <TitleBar navigation={navigation} />
      <div className="flex min-h-0 flex-1">
        <Sidebar
          collapsed={sidebar.collapsed}
          modpack={MODPACK}
          action={action}
          update={update}
          profile={profile}
          onToggle={sidebar.toggle}
          onSettings={() => setSettingsOpen(true)}
          onSignOut={session.signOut}
        />
        <ModpackPage
          modpack={MODPACK}
          action={action}
          notice={
            <MainNotice
              action={action}
              session={session}
              appReachable={profile.appReachable}
              updateError={update.available?.error ?? null}
            />
          }
        />
      </div>
      <SettingsSheet
        open={settingsOpen}
        modpack={MODPACK}
        action={action}
        memory={memory}
        info={info}
        onOpenChange={setSettingsOpen}
      />
    </div>
  );
}
