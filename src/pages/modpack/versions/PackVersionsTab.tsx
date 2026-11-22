import { useMemo } from "react";
import { CurseforgeUnavailable } from "@/components/curseforge-unavailable";
import type { MainAction } from "@/hooks/use-main-action";
import { fileVersion, LOADER_LABELS } from "@/lib/contents";
import type { PackVersion } from "@/lib/modpacks";
import { VersionChangelogDialog } from "@/pages/modpack/components/VersionChangelogDialog";
import { useVersionChangelog } from "@/pages/modpack/hooks/use-version-changelog";
import {
  VersionsTable,
  type VersionRow,
} from "@/pages/modpack/versions/components/VersionsTable";
import type { PackVersionList } from "@/pages/modpack/versions/hooks/use-pack-versions";

interface PackVersionsTabProps {
  name: string;
  action: MainAction;
  list: PackVersionList;
  unavailable: boolean;
  onOpenSettings: () => void;
}

function rowOf(file: PackVersion, name: string): VersionRow<PackVersion> {
  return {
    id: file.id,
    version: fileVersion(file, name, null),
    releasedAt: file.publishedAt,
    minecraft: file.gameVersions.join(", "),
    loader: file.loaders
      .map((loader) => LOADER_LABELS[loader] ?? loader)
      .join(", "),
    fits: file.fits,
    source: file,
  };
}

function olderNote(): string {
  return "This is not the newest version. The launcher keeps it until you install the newest version again.";
}

export function PackVersionsTab({
  name,
  action,
  list,
  unavailable,
  onOpenSettings,
}: PackVersionsTabProps) {
  const changelog = useVersionChangelog();
  const rows = useMemo(
    () => list.files.map((file) => rowOf(file, name)),
    [list.files, name],
  );

  return (
    <>
      <VersionsTable
        rows={rows}
        list={list}
        held={list.held}
        newest={list.newest}
        installed={Boolean(action.installed)}
        busy={action.busy}
        empty="No version of this modpack is listed."
        olderNote={olderNote}
        instead={
          unavailable && (
            <CurseforgeUnavailable onOpenSettings={onOpenSettings} />
          )
        }
        onRepair={action.repair}
        onNewest={action.update}
        onOlder={(file) => action.install(file.id)}
        onOpen={changelog.open}
      />
      {changelog.changelog && (
        <VersionChangelogDialog
          name={name}
          version={fileVersion(changelog.changelog.file, name, null)}
          installed={changelog.changelog.file.id === list.held}
          changelog={changelog.changelog}
          onClose={changelog.close}
        />
      )}
    </>
  );
}
