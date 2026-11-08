import type { RefObject } from "react";
import type { LauncherUpdate } from "@/hooks/use-launcher-update";
import type { MainAction } from "@/hooks/use-main-action";
import type { Navigation } from "@/hooks/use-navigation";
import { useReleaseNotes } from "@/hooks/use-release-notes";
import type { LauncherValues } from "@/lib/settings";
import { useUpdateNotices } from "@/screens/hooks/use-update-notices";

interface MainNoticesInput {
  instance: string;
  modpack: string;
  update: LauncherUpdate;
  action: MainAction;
  latest: RefObject<MainAction | null>;
  navigation: Navigation;
  stored: LauncherValues | null;
  contentUpdates: number;
}

export function useMainNotices({
  instance,
  modpack,
  update,
  action,
  latest,
  navigation,
  stored,
  contentUpdates,
}: MainNoticesInput) {
  const releaseNotes = useReleaseNotes(action.ready, stored?.releaseNotesShown);
  useUpdateNotices({
    stored,
    launcher: update,
    instance,
    modpack,
    packUpdate:
      action.checked && action.action === "update" && !action.busy
        ? action.latest
        : null,
    contentUpdates,
    onContents: navigation.page === "contents",
    onUpdatePack: () => {
      const now = latest.current;
      if (now && !now.busy && now.action === "update") now.run();
    },
    onOpenContents: () => navigation.go("contents"),
  });
  return releaseNotes;
}
