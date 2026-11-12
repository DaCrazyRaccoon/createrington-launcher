import { useCallback, useMemo } from "react";
import { Progress } from "@createrington/ui";
import { X } from "lucide-react";
import { KIND_LABELS, type ActiveDownload } from "@/lib/downloads";
import { percent, progressFigures } from "@/lib/mainAction";
import {
  DataTable,
  DataTableScroller,
  type DataTableAction,
  type DataTableColumn,
} from "@/components/ui/data-table";
import { EmptyState } from "@/components/ui/empty-state";
import {
  EDGE_PADDING,
  HEAD_CELL,
  NameCell,
  ROW_HEIGHT,
} from "@/pages/downloads/components/DownloadCells";

function ProgressCell({ item }: { item: ActiveDownload }) {
  const { progress } = item;
  if (item.queued) {
    return <span className="text-muted-foreground">{progress.label}</span>;
  }
  const figures = progressFigures(progress);
  return (
    <div className="min-w-0">
      <div className="mb-1.5 flex justify-between gap-3 text-xs">
        <span className="truncate">{progress.label}</span>
        {figures && (
          <span className="text-muted-foreground whitespace-nowrap tabular-nums">
            {figures}
          </span>
        )}
      </div>
      <Progress value={percent(progress)} className="h-1.5" />
    </div>
  );
}

interface ActiveTableProps {
  active: ActiveDownload[];
  onCancel: (instance: string) => void;
}

export function ActiveTable({ active, onCancel }: ActiveTableProps) {
  const columns = useMemo<DataTableColumn<ActiveDownload>[]>(
    () => [
      {
        key: "name",
        header: "Name",
        width: 240,
        grow: 3,
        render: (item) => (
          <NameCell
            kind={item.kind}
            iconUrl={item.iconUrl}
            name={item.name}
            detail={item.detail}
          />
        ),
      },
      {
        key: "type",
        header: "Type",
        width: 124,
        grow: 1,
        cellClassName: "text-muted-foreground",
        render: (item) => KIND_LABELS[item.kind],
      },
      {
        key: "progress",
        header: "Progress",
        width: 280,
        grow: 2,
        render: (item) => <ProgressCell item={item} />,
      },
    ],
    [],
  );

  const actions = useCallback(
    (item: ActiveDownload): DataTableAction[] =>
      item.queued
        ? []
        : [
            {
              label: "Cancel",
              icon: X,
              disabled: !item.cancellable,
              onClick: () => onCancel(item.instance),
            },
          ],
    [onCancel],
  );

  return (
    <DataTableScroller>
      {active.length === 0 ? (
        <EmptyState>Nothing is downloading</EmptyState>
      ) : (
        <DataTable
          columns={columns}
          rows={active}
          rowKey={(item) => item.key}
          actions={actions}
          actionSlots={1}
          rowHeight={ROW_HEIGHT}
          edgePadding={EDGE_PADDING}
          headerClassName="[&_tr]:border-b-0"
          headCellClassName={HEAD_CELL}
        />
      )}
    </DataTableScroller>
  );
}
