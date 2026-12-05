import { t } from "@lingui/core/macro";
import { useMemo, useState } from "react";
import type { MainAction } from "@/hooks/use-main-action";
import { loaderLine } from "@/lib/loaders";
import type { PackRelease } from "@/lib/releases";
import { ChangelogDialog } from "@/pages/modpack/versions/components/changelog-dialog";
import {
  VersionsTable,
  type VersionRow,
} from "@/pages/modpack/versions/components/versions-table";
import type { Releases } from "@/pages/modpack/versions/hooks/use-releases";

interface VersionsTabProps {
  action: MainAction;
  list: Releases;
}

function rowOf(release: PackRelease): VersionRow<PackRelease> {
  return {
    id: release.version,
    version: release.version,
    releasedAt: release.releasedAt,
    minecraft: release.minecraftVersion,
    loader: loaderLine(release.modLoader.name, release.modLoader.version),
    fits: true,
    source: release,
  };
}

function olderNote(version: string): string {
  return t`The server runs the latest release, so you may not be able to join. ${version} stays pinned until you install the latest release.`;
}

export function VersionsTab({ action, list }: VersionsTabProps) {
  const [open, setOpen] = useState<PackRelease | null>(null);
  const rows = useMemo(() => list.releases.map(rowOf), [list.releases]);

  return (
    <>
      <VersionsTable
        rows={rows}
        list={list}
        held={action.installed}
        newest={action.latest}
        installed={Boolean(action.installed)}
        busy={action.busy}
        empty={t`No versions yet`}
        olderNote={olderNote}
        onRepair={action.repair}
        onNewest={action.action === "play" ? action.update : action.run}
        onOlder={(release) => action.install(release.version)}
        onOpen={setOpen}
      />
      <ChangelogDialog
        release={open}
        installed={action.installed}
        latest={action.latest}
        onClose={() => setOpen(null)}
      />
    </>
  );
}
