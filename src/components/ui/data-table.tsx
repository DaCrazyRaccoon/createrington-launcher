import type { ComponentProps, MouseEvent } from "react";
import { cn, TableBody, TableHeader } from "@createrington/ui";
import { trackWidths } from "@/lib/trackWidths";
import {
  ACTION_BUTTON_WIDTH,
  DataTableHeadRow,
  DataTableLoadingRow,
  DataTableRow,
  Spacer,
  type DataTableAction,
  type DataTableColumn,
} from "@/components/ui/data-table-rows";

export type { DataTableAction, DataTableColumn };

const DEFAULT_LOADING_ROWS = 10;
const CELL_SIDE_PADDING = 16;
const ACTION_GAP = 8;

interface DataTableProps<T> {
  columns: DataTableColumn<T>[];
  rows: T[];
  rowKey: (row: T) => string | number;
  onRowClick?: (row: T) => void;
  onRowContextMenu?: (row: T, event: MouseEvent<HTMLTableRowElement>) => void;
  rowClassName?: (row: T) => string | undefined;
  actions?: (row: T) => DataTableAction[];
  actionSlots?: 1 | 2;
  edgePadding?: number;
  headerClassName?: string;
  headCellClassName?: string;
  loading?: boolean;
  loadingRows?: number;
  spacers?: { before: number; after: number };
  firstIndex?: number;
  rowHeight?: number;
}

export function DataTableScroller({
  className,
  ...props
}: ComponentProps<"div">) {
  return (
    <div className={cn("min-h-0 flex-1 overflow-auto", className)} {...props} />
  );
}

export function DataTable<T>({
  columns,
  rows,
  rowKey,
  onRowClick,
  onRowContextMenu,
  rowClassName,
  actions,
  actionSlots = 2,
  edgePadding = CELL_SIDE_PADDING,
  headerClassName,
  headCellClassName,
  loading = false,
  loadingRows = DEFAULT_LOADING_ROWS,
  spacers,
  firstIndex = 0,
  rowHeight,
}: DataTableProps<T>) {
  const hasActions = Boolean(actions);
  const span = columns.length + (hasActions ? 1 : 0);
  const actionsWidth =
    CELL_SIDE_PADDING +
    edgePadding +
    actionSlots * ACTION_BUTTON_WIDTH +
    (actionSlots - 1) * ACTION_GAP;
  const edgeExtra = edgePadding - CELL_SIDE_PADDING;
  const tracks = columns.map((column, index) => {
    const edges =
      Number(index === 0) + Number(!hasActions && index === columns.length - 1);
    return { width: column.width + edges * edgeExtra, grow: column.grow };
  });
  const { minWidth, widths } = trackWidths(
    tracks,
    hasActions ? actionsWidth : 0,
  );

  return (
    <div className="@container" style={{ minWidth }}>
      <table
        aria-busy={loading}
        className="w-full table-fixed caption-bottom text-sm"
      >
        <colgroup>
          {columns.map((column, index) => (
            <col key={column.key} style={{ width: widths[index] }} />
          ))}
          {hasActions && <col style={{ width: actionsWidth }} />}
        </colgroup>
        <TableHeader className={headerClassName ?? "bg-sidebar-accent/50"}>
          <DataTableHeadRow
            columns={columns}
            hasActions={hasActions}
            edgePadding={edgePadding}
            headCellClassName={headCellClassName}
          />
        </TableHeader>
        <TableBody>
          {loading &&
            Array.from({ length: loadingRows }, (_, index) => (
              <DataTableLoadingRow
                key={index}
                columns={columns}
                hasActions={hasActions}
                actionSlots={actionSlots}
                edgePadding={edgePadding}
                rowHeight={rowHeight}
              />
            ))}
          {!loading && spacers && (
            <Spacer height={spacers.before} span={span} />
          )}
          {!loading &&
            rows.map((row, position) => {
              const key = rowKey(row);
              return (
                <DataTableRow
                  key={key}
                  rowKey={key}
                  row={row}
                  index={firstIndex + position}
                  columns={columns}
                  edgePadding={edgePadding}
                  actions={actions}
                  rowClassName={rowClassName}
                  rowHeight={rowHeight}
                  onRowClick={onRowClick}
                  onRowContextMenu={onRowContextMenu}
                />
              );
            })}
          {!loading && spacers && <Spacer height={spacers.after} span={span} />}
        </TableBody>
      </table>
    </div>
  );
}
