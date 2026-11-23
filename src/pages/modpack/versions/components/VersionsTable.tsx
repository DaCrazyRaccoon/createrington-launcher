import { useRef, useState, type ReactNode } from "react";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@createrington/ui";
import { Download, FileText, Wrench } from "lucide-react";
import {
  DataTable,
  DataTableScroller,
  type DataTableAction,
  type DataTableColumn,
} from "@/components/ui/data-table";
import { AlertDialogContent } from "@/components/ui/dialog";
import { EmptyState, ErrorState } from "@/components/ui/empty-state";
import { Hint } from "@/components/ui/hint";
import { PagePanel } from "@/components/ui/page-panel";
import { Paginator } from "@/components/ui/paginator";
import { releaseDate } from "@/lib/changelog";
import { VersionBadges } from "@/pages/modpack/versions/components/VersionBadges";
import type { Paging } from "@/pages/modpack/versions/hooks/use-paged-list";

export interface VersionRow<Source> {
  id: string;
  version: string;
  releasedAt: string | null;
  minecraft: string;
  loader: string;
  fits: boolean;
  source: Source;
}

interface VersionsTableProps<Source> {
  rows: VersionRow<Source>[];
  list: Paging;
  held: string | null;
  newest: string | null;
  installed: boolean;
  busy: boolean;
  empty: string;
  olderNote: (version: string) => string;
  instead?: ReactNode;
  onRepair: () => void;
  onNewest: () => void;
  onOlder: (source: Source) => void;
  onOpen: (source: Source) => void;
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

function ReleasedCell({ releasedAt }: { releasedAt: string | null }) {
  const date = releaseDate(releasedAt);
  if (!date) return null;
  return (
    <Hint text={date.toLocaleDateString(undefined, FULL_DATE)} side="top">
      <span>{date.toLocaleDateString()}</span>
    </Hint>
  );
}

export function VersionsTable<Source>({
  rows,
  list,
  held,
  newest,
  installed,
  busy,
  empty,
  olderNote,
  instead,
  onRepair,
  onNewest,
  onOlder,
  onOpen,
}: VersionsTableProps<Source>) {
  const [older, setOlder] = useState<VersionRow<Source> | null>(null);
  const [confirming, setConfirming] = useState(false);
  const scroller = useRef<HTMLDivElement>(null);
  const total = list.pagination?.total ?? 0;

  const columns: DataTableColumn<VersionRow<Source>>[] = [
    {
      key: "version",
      header: "Version",
      width: 216,
      grow: 2,
      render: (row) => (
        <div className="flex min-w-0 items-center gap-1.5">
          <span className="min-w-0 truncate font-mono text-[13.5px]">
            {row.version}
          </span>
          <VersionBadges version={row.id} installed={held} latest={newest} />
        </div>
      ),
    },
    {
      key: "released",
      header: "Released",
      width: 110,
      grow: 1,
      cellClassName: "text-muted-foreground",
      render: (row) => <ReleasedCell releasedAt={row.releasedAt} />,
    },
    {
      key: "minecraft",
      header: "Minecraft",
      width: 100,
      grow: 1,
      cellClassName: "text-muted-foreground",
      render: (row) => <span className="block truncate">{row.minecraft}</span>,
    },
    {
      key: "loader",
      header: "Mod loader",
      width: 112,
      grow: 2,
      cellClassName: "text-muted-foreground",
      render: (row) => <span className="block truncate">{row.loader}</span>,
    },
  ];

  function rowActions(row: VersionRow<Source>): DataTableAction[] {
    const changelog: DataTableAction = {
      label: "Changelog",
      icon: FileText,
      onClick: () => onOpen(row.source),
    };
    if (row.id === held) {
      return [
        { label: "Repair", icon: Wrench, disabled: busy, onClick: onRepair },
        changelog,
      ];
    }
    if (!row.fits) return [changelog];
    if (row.id === newest) {
      return [
        {
          label: installed ? "Update" : "Install",
          icon: Download,
          disabled: busy,
          onClick: onNewest,
        },
        changelog,
      ];
    }
    return [
      {
        label: "Install",
        icon: Download,
        disabled: busy,
        onClick: () => {
          setOlder(row);
          setConfirming(true);
        },
      },
      changelog,
    ];
  }

  function goTo(page: number) {
    list.goTo(page);
    scroller.current?.scrollTo({ top: 0 });
  }

  return (
    <>
      <PagePanel label="Versions">
        <DataTableScroller ref={scroller}>
          {instead ? (
            <div className="flex justify-center px-4 py-8">{instead}</div>
          ) : list.failed ? (
            <ErrorState
              error={list.error}
              retryAt={list.retryAt}
              onRetry={list.retry}
            >
              The versions could not be loaded.
            </ErrorState>
          ) : !list.loading && total === 0 ? (
            <EmptyState>{empty}</EmptyState>
          ) : (
            <DataTable
              columns={columns}
              rows={rows}
              rowKey={(row) => row.id}
              actions={rowActions}
              actionSlots={2}
              edgePadding={EDGE_PADDING}
              headerClassName="[&_tr]:border-b-0"
              headCellClassName={HEAD_CELL}
              loading={list.loading}
              loadingRows={list.loadingRows}
              onRowClick={(row) => onOpen(row.source)}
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
      </PagePanel>
      <AlertDialog open={confirming} onOpenChange={setConfirming}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>Install {older?.version}?</AlertDialogTitle>
            <AlertDialogDescription>
              {older && olderNote(older.version)}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>Cancel</AlertDialogCancel>
            <AlertDialogAction
              onClick={() => {
                if (older) onOlder(older.source);
              }}
            >
              Install
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </>
  );
}
