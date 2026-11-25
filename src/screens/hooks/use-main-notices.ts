import type { LauncherUpdate } from "@/hooks/use-launcher-update";
import type { Navigation } from "@/hooks/use-navigation";
import { useReleaseNotes } from "@/screens/hooks/use-release-notes";
import { useCrashNotice } from "@/screens/hooks/use-crash-notice";
import type { OwnedInstanceState } from "@/screens/hooks/use-instance-state";
import { useSetAsideNotice } from "@/screens/hooks/use-set-aside-notice";
import { useUpdateNotices } from "@/screens/hooks/use-update-notices";

interface MainNoticesInput {
  state: OwnedInstanceState;
  update: LauncherUpdate;
  navigation: Navigation;
  onDiagnostics: () => void;
}

export function useMainNotices({
  state,
  update,
  navigation,
  onDiagnostics,
}: MainNoticesInput) {
  const { action, latest } = state;
  const stored = state.settings.stored;
  const releaseNotes = useReleaseNotes(action.ready, stored?.releaseNotesShown);
  useUpdateNotices({
    stored,
    launcher: update,
    instance: state.instance.id,
    modpack: state.modpack.name,
    packUpdate:
      action.checked && action.action === "update" && !action.busy
        ? action.latest
        : null,
    contentUpdates: state.updates.byPath.size,
    onContents: navigation.page === "contents",
    onUpdatePack: () => {
      const now = latest.current;
      if (now && !now.busy && now.action === "update") now.run();
    },
    onOpenContents: () => navigation.go("contents"),
  });
  useCrashNotice(onDiagnostics);
  useSetAsideNotice();
  return releaseNotes;
}
