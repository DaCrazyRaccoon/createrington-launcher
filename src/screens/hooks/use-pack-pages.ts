import { useMemo } from "react";
import type { MainAction } from "@/hooks/use-main-action";
import type { Page } from "@/hooks/use-navigation";
import type { Session } from "@/hooks/use-session";
import type { Instance } from "@/lib/instances";
import { contentPreferences, type LauncherValues } from "@/lib/settings";
import { useContentActions } from "@/pages/modpack/contents/hooks/use-content-actions";
import { useContentUpdates } from "@/pages/modpack/contents/hooks/use-content-updates";
import { useContents } from "@/pages/modpack/contents/hooks/use-contents";
import type { OptionsForm } from "@/pages/modpack/options/hooks/use-options-form";
import { usePackVersions } from "@/pages/modpack/versions/hooks/use-pack-versions";
import { useReleases } from "@/pages/modpack/versions/hooks/use-releases";

interface PackPagesInput {
  instance: Instance;
  page: Page;
  action: MainAction;
  stored: LauncherValues | null;
  options: OptionsForm;
  onRefused: Session["refuse"];
}

export function usePackPages({
  instance,
  page,
  action,
  stored,
  options,
  onRefused,
}: PackPagesInput) {
  const sitePack =
    instance.origin.source === "modrinth" ||
    instance.origin.source === "curseforge";
  const releases = useReleases(
    instance.id,
    page === "versions" && !sitePack,
    action,
    onRefused,
  );
  const packVersions = usePackVersions(
    instance.id,
    page === "versions" && sitePack,
    action,
  );
  const contents = useContents(instance.id, page === "contents", action);
  const updatesOnStart = stored?.contentUpdatesOnStart === true;
  const updates = useContentUpdates({
    instance: instance.id,
    managed: options.stored?.contentManagement === true,
    wanted: page === "contents" || updatesOnStart,
    contents,
    eager: updatesOnStart,
  });
  const content = useMemo(() => contentPreferences(stored), [stored]);
  const contentActions = useContentActions(
    instance.id,
    contents,
    action.joinContent,
  );
  return {
    releases,
    packVersions: sitePack ? packVersions : null,
    contents,
    updates,
    content,
    contentActions,
  };
}
