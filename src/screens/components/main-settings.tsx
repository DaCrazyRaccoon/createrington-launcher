import { lazy, Suspense } from "react";
import { useInstance } from "@/hooks/use-instance";
import type { LauncherInfo } from "@/lib/launcher";
import { loadChunk } from "@/lib/ui-log";
import type { SettingsDialogState } from "@/screens/hooks/use-settings-dialog";

const SettingsDialog = lazy(() =>
  loadChunk(() => import("@/pages/settings/settings-dialog")).then(
    (module) => ({
      default: module.SettingsDialog,
    }),
  ),
);

interface MainSettingsProps {
  dialog: SettingsDialogState;
  info: LauncherInfo | null;
  onOpenOptions: (instance: string) => void;
  onSignOut: (account: string) => void;
}

export function MainSettings({
  dialog,
  info,
  onOpenOptions,
  onSignOut,
}: MainSettingsProps) {
  const { settings, profile, session, action, library, downloads } =
    useInstance();
  const downloading = downloads.active.length > 0;

  if (!dialog.loaded) return null;

  return (
    <Suspense fallback={null}>
      <SettingsDialog
        open={dialog.open}
        section={dialog.section}
        info={info}
        form={settings}
        profile={profile}
        session={session}
        playing={action.playing}
        busy={library.playing !== null || downloading}
        downloading={downloading}
        onSectionChange={dialog.setSection}
        onOpenOptions={onOpenOptions}
        onSignOut={onSignOut}
        onClose={() => {
          if (!settings.draft.holds()) dialog.hide();
        }}
      />
    </Suspense>
  );
}
