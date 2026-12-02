import { t } from "@lingui/core/macro";
import { useRef, useState, type ReactNode } from "react";
import { Download, FileText, Wrench } from "lucide-react";
import {
  DataTable,
  DataTableScroller,
  type DataTableAction,
  type DataTableColumn,
} from "@/components/ui/data-table";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { EmptyState, ErrorState } from "@/components/ui/empty-state";
import { Hint } from "@/components/ui/hint";
import { PagePanel } from "@/components/ui/page-panel";
import { Paginator } from "@/pages/modpack/versions/components/paginator";
import { releaseDate } from "@/lib/changelog";
import { dateLabel } from "@/lib/format";
import { VersionBadges } from "@/pages/modpack/versions/components/version-badges";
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

function ReleasedCell({ releasedAt }: { releasedAt: string | null }) {
  const date = releaseDate(releasedAt);
  if (!date) return null;
  return (
    <Hint text={dateLabel(date, FULL_DATE)} side="top">
      <span>{dateLabel(date)}</span>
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
  const scroller = useRef<HTMLDivElement>(null);
  const total = list.pagination?.total ?? 0;
  const olderVersion = older?.version ?? "";

  const columns: DataTableColumn<VersionRow<Source>>[] = [
    {
      key: "version",
      header: t`Version`,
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
      header: t`Released`,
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
      header: t`Loader`,
      width: 112,
      grow: 2,
      cellClassName: "text-muted-foreground",
      render: (row) => <span className="block truncate">{row.loader}</span>,
    },
  ];

  function rowActions(row: VersionRow<Source>): DataTableAction[] {
    const changelog: DataTableAction = {
      label: t`Changelog`,
      icon: FileText,
      onClick: () => onOpen(row.source),
    };
    if (row.id === held) {
      return [
        {
          label: t`Repair`,
          icon: Wrench,
          disabled: busy,
          onClick: onRepair,
        },
        changelog,
      ];
    }
    if (!row.fits) return [changelog];
    if (row.id === newest) {
      return [
        {
          label: installed ? t`Update` : t`Install`,
          icon: Download,
          disabled: busy,
          onClick: onNewest,
        },
        changelog,
      ];
    }
    return [
      {
        label: t`Install`,
        icon: Download,
        disabled: busy,
        onClick: () => setOlder(row),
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
      <PagePanel label={t`Versions`}>
        <DataTableScroller ref={scroller}>
          {instead ? (
            <div className="flex justify-center px-4 py-8">{instead}</div>
          ) : list.failed ? (
            <ErrorState
              error={list.error}
              retryAt={list.retryAt}
              onRetry={list.retry}
            >
              {t`Could not load the versions.`}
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
              stickyHead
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
              onPageChange={goTo}
            />
          </div>
        )}
      </PagePanel>
      <ConfirmDialog
        open={older !== null}
        title={t`Install ${olderVersion}?`}
        description={older && olderNote(older.version)}
        confirmLabel={t`Install`}
        onClose={() => setOlder(null)}
        onConfirm={() => {
          if (older) onOlder(older.source);
        }}
      />
    </>
  );
}
