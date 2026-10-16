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
import type { Releases } from "@/pages/modpack/versions/hooks/use-releases";
import { loaderLabel, releaseDate } from "@/lib/changelog";
import type { PackRelease } from "@/lib/releases";
import { ChangelogDialog } from "@/pages/modpack/versions/components/ChangelogDialog";
import {
  DataTable,
  DataTableScroller,
  type DataTableAction,
  type DataTableColumn,
} from "@/components/ui/data-table";
import { Hint } from "@/components/ui/hint";
import { Paginator } from "@/components/ui/paginator";
import { VersionBadges } from "@/pages/modpack/versions/components/VersionBadges";

interface VersionsTabProps {
  action: MainAction;
  list: Releases;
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

function ReleasedCell({ release }: { release: PackRelease }) {
  const date = releaseDate(release.releasedAt);
  if (!date) return null;
  return (
    <Hint text={date.toLocaleDateString(undefined, FULL_DATE)} side="top">
      <span>{date.toLocaleDateString()}</span>
    </Hint>
  );
}

export function VersionsTab({ action, list }: VersionsTabProps) {
  const [open, setOpen] = useState<PackRelease | null>(null);
  const [older, setOlder] = useState<string | null>(null);
  const [confirming, setConfirming] = useState(false);
  const scroller = useRef<HTMLDivElement>(null);
  const total = list.pagination?.total ?? 0;

  const columns: DataTableColumn<PackRelease>[] = [
    {
      key: "version",
      header: "Version",
      width: 228,
      grow: 2,
      render: (release) => (
        <div className="flex min-w-0 items-center gap-1.5">
          <span className="min-w-0 truncate font-mono text-[13.5px]">
            {release.version}
          </span>
          <VersionBadges
            version={release.version}
            installed={action.installed}
            latest={action.latest}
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
      render: (release) =>
        releaseDate(release.releasedAt) && <ReleasedCell release={release} />,
    },
    {
      key: "minecraft",
      header: "Minecraft",
      width: 100,
      grow: 1,
      cellClassName: "text-muted-foreground",
      render: (release) => release.minecraftVersion,
    },
    {
      key: "loader",
      header: "Mod loader",
      width: 120,
      grow: 2,
      cellClassName: "text-muted-foreground",
      render: (release) => (
        <span className="block truncate">{loaderLabel(release.modLoader)}</span>
      ),
    },
  ];

  function rowActions(release: PackRelease): DataTableAction[] {
    const changelog: DataTableAction = {
      label: "Changelog",
      icon: FileText,
      onClick: () => setOpen(release),
    };
    if (release.version === action.installed) {
      return [
        {
          label: "Repair",
          icon: Wrench,
          disabled: action.busy,
          onClick: action.repair,
        },
        changelog,
      ];
    }
    if (release.version === action.latest) {
      return [
        {
          label: action.installed ? "Update" : "Install",
          icon: Download,
          disabled: action.busy,
          onClick: action.action === "play" ? action.update : action.run,
        },
        changelog,
      ];
    }
    return [
      {
        label: "Install",
        icon: Download,
        disabled: action.busy,
        onClick: () => {
          setOlder(release.version);
          setConfirming(true);
        },
      },
      changelog,
    ];
  }

  function installOlder() {
    if (older) action.install(older);
  }

  function goTo(page: number) {
    list.goTo(page);
    scroller.current?.scrollTo({ top: 0 });
  }

  return (
    <section aria-label="Versions" className="relative flex min-h-0 flex-1">
      <div className="bg-card border-border flex min-w-0 flex-1 flex-col overflow-hidden border-t">
        <DataTableScroller ref={scroller}>
          {list.failed ? (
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
              No version of this modpack can be installed yet.
            </p>
          ) : (
            <DataTable
              columns={columns}
              rows={list.releases}
              rowKey={(release) => release.version}
              actions={rowActions}
              actionSlots={2}
              edgePadding={EDGE_PADDING}
              headerClassName="[&_tr]:border-b-0"
              headCellClassName={HEAD_CELL}
              loading={list.loading}
              loadingRows={list.loadingRows}
              onRowClick={setOpen}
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
      <ChangelogDialog
        release={open}
        installed={action.installed}
        latest={action.latest}
        onClose={() => setOpen(null)}
      />
      <AlertDialog open={confirming} onOpenChange={setConfirming}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>Install {older}?</AlertDialogTitle>
            <AlertDialogDescription>
              The server runs the newest release, so you may not be able to join
              it with this one. The launcher keeps {older} until you install the
              newest release again.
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
