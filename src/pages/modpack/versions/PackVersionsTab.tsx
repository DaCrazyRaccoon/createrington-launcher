import { useRef, useState } from "react";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  Button,
} from "@createrington/ui";
import { AlertDialogContent } from "@/components/ui/dialog";
import { Download, FileText, Wrench } from "lucide-react";
import type { MainAction } from "@/hooks/use-main-action";
import { useVersionChangelog } from "@/pages/modpack/hooks/use-version-changelog";
import type { PackVersionList } from "@/pages/modpack/versions/hooks/use-pack-versions";
import { VersionChangelogDialog } from "@/pages/modpack/components/VersionChangelogDialog";
import { releaseDate } from "@/lib/changelog";
import { fileVersion, LOADER_LABELS, type ContentFile } from "@/lib/contents";
import { CURSEFORGE_NEEDS_KEY, CURSEFORGE_UNAVAILABLE } from "@/lib/curseforge";
import type { PackVersion } from "@/lib/modpacks";
import {
  DataTable,
  DataTableScroller,
  type DataTableAction,
  type DataTableColumn,
} from "@/components/ui/data-table";
import { Hint } from "@/components/ui/hint";
import { Notice } from "@/components/ui/notice";
import { Paginator } from "@/components/ui/paginator";
import { VersionBadges } from "@/pages/modpack/versions/components/VersionBadges";

interface PackVersionsTabProps {
  name: string;
  action: MainAction;
  list: PackVersionList;
  unavailable: boolean;
  onOpenSettings: () => void;
}

const FULL_DATE: Intl.DateTimeFormatOptions = {
  weekday: "short",
  month: "short",
  day: "numeric",
  year: "numeric",
  hour: "numeric",
  minute: "2-digit",
};

const EDGE_PADDING = 24;

const HEAD_CELL =
  "sticky top-0 z-10 bg-[color-mix(in_oklab,var(--muted)_50%,var(--card))] shadow-[inset_0_-1px_0_var(--border)]";

function ReleasedCell({ publishedAt }: { publishedAt: string | null }) {
  const date = releaseDate(publishedAt);
  if (!date) return null;
  return (
    <Hint text={date.toLocaleDateString(undefined, FULL_DATE)} side="top">
      <span>{date.toLocaleDateString()}</span>
    </Hint>
  );
}

export function PackVersionsTab({
  name,
  action,
  list,
  unavailable,
  onOpenSettings,
}: PackVersionsTabProps) {
  const [older, setOlder] = useState<PackVersion | null>(null);
  const changelog = useVersionChangelog();
  const scroller = useRef<HTMLDivElement>(null);
  const total = list.pagination?.total ?? 0;
  const versionOf = (file: ContentFile) => fileVersion(file, name, null);

  const columns: DataTableColumn<PackVersion>[] = [
    {
      key: "version",
      header: "Version",
      width: 228,
      grow: 2,
      render: (file) => (
        <div className="flex min-w-0 items-center gap-1.5">
          <span className="min-w-0 truncate font-mono text-[13.5px]">
            {versionOf(file)}
          </span>
          <VersionBadges
            version={file.id}
            installed={list.held}
            latest={list.newest}
          />
        </div>
      ),
    },
    {
      key: "released",
      header: "Released",
      width: 110,
      grow: 1,
      cellClassName: "text-muted-foreground",
      render: (file) => <ReleasedCell publishedAt={file.publishedAt} />,
    },
    {
      key: "minecraft",
      header: "Minecraft",
      width: 100,
      grow: 1,
      cellClassName: "text-muted-foreground",
      render: (file) => (
        <span className="block truncate">{file.gameVersions.join(", ")}</span>
      ),
    },
    {
      key: "loader",
      header: "Mod loader",
      width: 120,
      grow: 2,
      cellClassName: "text-muted-foreground",
      render: (file) => (
        <span className="block truncate">
          {file.loaders
            .map((loader) => LOADER_LABELS[loader] ?? loader)
            .join(", ")}
        </span>
      ),
    },
  ];

  function rowActions(file: PackVersion): DataTableAction[] {
    const changelogAction: DataTableAction = {
      label: "Changelog",
      icon: FileText,
      onClick: () => changelog.open(file),
    };
    if (file.id === list.held) {
      return [
        {
          label: "Repair",
          icon: Wrench,
          disabled: action.busy,
          onClick: action.repair,
        },
        changelogAction,
      ];
    }
    if (!file.fits) return [changelogAction];
    if (file.id === list.newest) {
      return [
        {
          label: action.installed ? "Update" : "Install",
          icon: Download,
          disabled: action.busy,
          onClick: action.update,
        },
        changelogAction,
      ];
    }
    return [
      {
        label: "Install",
        icon: Download,
        disabled: action.busy,
        onClick: () => setOlder(file),
      },
      changelogAction,
    ];
  }

  function installOlder() {
    if (older) action.install(older.id);
  }

  function goTo(page: number) {
    list.goTo(page);
    scroller.current?.scrollTo({ top: 0 });
  }

  return (
    <section aria-label="Versions" className="relative flex min-h-0 flex-1">
      <div className="bg-card border-border flex min-w-0 flex-1 flex-col overflow-hidden border-t">
        <DataTableScroller ref={scroller}>
          {unavailable ? (
            <div className="flex justify-center px-4 py-8">
              <Notice
                title={CURSEFORGE_UNAVAILABLE}
                text={CURSEFORGE_NEEDS_KEY}
              >
                <Button variant="outline" size="sm" onClick={onOpenSettings}>
                  Open Settings
                </Button>
              </Notice>
            </div>
          ) : list.failed ? (
            <div className="text-destructive flex flex-col items-center gap-3 px-4 py-8 text-center">
              <p>The versions could not be loaded.</p>
              <Button
                variant="outline"
                size="sm"
                className="mb-1"
                onClick={list.retry}
              >
                Try again
              </Button>
            </div>
          ) : !list.loading && total === 0 ? (
            <p className="text-muted-foreground px-4 py-8 text-center">
              No version of this modpack is listed.
            </p>
          ) : (
            <DataTable
              columns={columns}
              rows={list.files}
              rowKey={(file) => file.id}
              actions={rowActions}
              actionSlots={2}
              onRowClick={(file) => changelog.open(file)}
              edgePadding={EDGE_PADDING}
              headerClassName="[&_tr]:border-b-0"
              headCellClassName={HEAD_CELL}
              loading={list.loading}
              loadingRows={list.loadingRows}
            />
          )}
        </DataTableScroller>
        {list.pagination && total > 0 && (
          <div className="border-border shrink-0 border-t px-6 py-2">
            <Paginator
              page={list.page}
              limit={list.pagination.limit}
              total={total}
              totalPages={list.pagination.totalPages}
              itemLabel="version"
              onPageChange={goTo}
            />
          </div>
        )}
      </div>
      {changelog.changelog && (
        <VersionChangelogDialog
          name={name}
          version={versionOf(changelog.changelog.file)}
          installed={changelog.changelog.file.id === list.held}
          changelog={changelog.changelog}
          onClose={changelog.close}
        />
      )}
      <AlertDialog
        open={older !== null}
        onOpenChange={(open) => {
          if (!open) setOlder(null);
        }}
      >
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>
              Install {older ? versionOf(older) : ""}?
            </AlertDialogTitle>
            <AlertDialogDescription>
              This is not the newest version. The launcher keeps it until you
              install the newest version again.
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>Cancel</AlertDialogCancel>
            <AlertDialogAction onClick={installOlder}>
              Install
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </section>
  );
}
