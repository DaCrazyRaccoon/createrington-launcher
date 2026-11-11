import { useCallback, useMemo, useRef } from "react";
import { Checkbox } from "@createrington/ui";
import { Trash2 } from "lucide-react";
import type { Downloads } from "@/hooks/use-downloads";
import { useRowWindow } from "@/hooks/use-row-window";
import { useToday } from "@/hooks/use-today";
import {
  detailOf,
  finishedLabel,
  KIND_LABELS,
  reasonOf,
  type DownloadEntry,
} from "@/lib/downloads";
import {
  DataTable,
  DataTableScroller,
  type DataTableAction,
  type DataTableColumn,
} from "@/components/ui/data-table";
import { StatusBadge } from "@/components/download-tiles";
import { EmptyState, ErrorState } from "@/components/ui/empty-state";
import {
  EDGE_PADDING,
  HEAD_CELL,
  NameCell,
  ROW_HEIGHT,
} from "@/pages/downloads/components/DownloadCells";

const LOADING_ROWS = 8;
const ROW_SIZES = { rowHeight: ROW_HEIGHT, headerHeight: 40, overscan: 8 };

const SOME_SELECTED =
  "data-[state=indeterminate]:border-primary data-[state=indeterminate]:bg-primary dark:data-[state=indeterminate]:bg-primary data-[state=indeterminate]:text-primary-foreground relative data-[state=indeterminate]:after:absolute data-[state=indeterminate]:after:inset-x-[3px] data-[state=indeterminate]:after:top-1/2 data-[state=indeterminate]:after:h-0.5 data-[state=indeterminate]:after:-translate-y-1/2 data-[state=indeterminate]:after:rounded-full data-[state=indeterminate]:after:bg-current data-[state=indeterminate]:[&_svg]:hidden";

function StatusCell({ entry }: { entry: DownloadEntry }) {
  const reason = reasonOf(entry);
  return (
    <div className="flex min-w-0 flex-col items-start">
      <StatusBadge status={entry.status} />
      {reason && (
        <span className="text-muted-foreground max-w-full truncate text-[11px] leading-3.5">
          {reason}
        </span>
      )}
    </div>
  );
}

interface HistoryTableProps {
  downloads: Downloads;
  selected: ReadonlySet<number>;
  chosen: number;
  onToggle: (id: number) => void;
  onToggleAll: () => void;
  onForget: (ids: number[]) => void;
}

export function HistoryTable({
  downloads,
  selected,
  chosen,
  onToggle,
  onToggleAll,
  onForget,
}: HistoryTableProps) {
  const scroller = useRef<HTMLDivElement>(null);
  const { history } = downloads;
  const range = useRowWindow(scroller, history.length, ROW_SIZES);
  const start = Math.min(range.start, history.length);
  const end = Math.min(range.end, history.length);
  const spacers = {
    before: start * ROW_HEIGHT,
    after: (history.length - end) * ROW_HEIGHT,
  };
  const all = history.length > 0 && chosen === history.length;
  const some = chosen > 0 && !all;
  const today = useToday();

  const columns = useMemo<DataTableColumn<DownloadEntry>[]>(() => {
    const now = new Date(today);
    return [
      {
        key: "select",
        header: (
          <Checkbox
            checked={all ? true : some ? "indeterminate" : false}
            aria-label="Select all"
            className={SOME_SELECTED}
            onCheckedChange={onToggleAll}
          />
        ),
        width: 44,
        grow: 0,
        cellClassName: "pr-3",
        headClassName: "pr-3",
        render: (entry) => (
          <Checkbox
            checked={selected.has(entry.id)}
            aria-label={`Select ${entry.name}`}
            onCheckedChange={() => onToggle(entry.id)}
          />
        ),
      },
      {
        key: "name",
        header: "Name",
        width: 240,
        grow: 3,
        cellClassName: "pl-0",
        headClassName: "pl-0",
        render: (entry) => (
          <NameCell
            kind={entry.kind}
            iconUrl={entry.iconUrl}
            name={entry.name}
            detail={detailOf(entry)}
          />
        ),
      },
      {
        key: "type",
        header: "Type",
        width: 124,
        grow: 1,
        cellClassName: "text-muted-foreground",
        render: (entry) => KIND_LABELS[entry.kind],
      },
      {
        key: "status",
        header: "Status",
        width: 176,
        grow: 1,
        render: (entry) => <StatusCell entry={entry} />,
      },
      {
        key: "finished",
        header: "Finished",
        width: 172,
        grow: 1,
        cellClassName: "text-muted-foreground whitespace-nowrap tabular-nums",
        render: (entry) => finishedLabel(entry.finishedAt, now),
      },
    ];
  }, [all, some, selected, today, onToggle, onToggleAll]);

  const actions = useCallback(
    (entry: DownloadEntry): DataTableAction[] => [
      {
        label: "Delete",
        icon: Trash2,
        tone: "destructive",
        hint: false,
        onClick: () => onForget([entry.id]),
      },
    ],
    [onForget],
  );

  const rowClass = useCallback(
    (entry: DownloadEntry) =>
      selected.has(entry.id) ? "bg-selected hover:bg-selected" : undefined,
    [selected],
  );

  return (
    <DataTableScroller
      ref={scroller}
      className={chosen > 0 ? "pb-18" : undefined}
    >
      {downloads.failed && history.length === 0 ? (
        <ErrorState onRetry={downloads.retry}>
          The downloads could not be read.
        </ErrorState>
      ) : !downloads.loading && history.length === 0 ? (
        <EmptyState>No downloads yet</EmptyState>
      ) : (
        <DataTable
          columns={columns}
          rows={history.slice(start, end)}
          rowKey={(entry) => entry.id}
          rowClassName={rowClass}
          actions={actions}
          actionSlots={1}
          spacers={spacers}
          firstIndex={start}
          rowHeight={ROW_HEIGHT}
          edgePadding={EDGE_PADDING}
          headerClassName="[&_tr]:border-b-0"
          headCellClassName={HEAD_CELL}
          loading={downloads.loading}
          loadingRows={LOADING_ROWS}
        />
      )}
    </DataTableScroller>
  );
}
