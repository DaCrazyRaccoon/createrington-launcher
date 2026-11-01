import {
  memo,
  type ComponentProps,
  type CSSProperties,
  type KeyboardEvent,
  type MouseEvent,
  type ReactNode,
} from "react";
import {
  Button,
  cn,
  Skeleton,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@createrington/ui";
import type { LucideIcon } from "lucide-react";
import { trackWidths } from "@/lib/trackWidths";
import { Hint } from "@/components/ui/hint";

const DEFAULT_LOADING_ROWS = 10;
const CELL_SIDE_PADDING = 16;
const ACTION_BUTTON_WIDTH = 38;
const ACTION_GAP = 8;
const INTERACTIVE_SELECTOR =
  "button, a, input, select, textarea, [role=menuitem], [role=checkbox], [data-row-action]";

const ALIGN_CLASSES = {
  left: "text-left",
  center: "text-center",
  right: "text-right",
} as const;

export interface DataTableColumn<T> {
  key: string;
  header?: ReactNode;
  width: number;
  grow?: number;
  align?: keyof typeof ALIGN_CLASSES;
  cellClassName?: string;
  headClassName?: string;
  render: (row: T, index: number) => ReactNode;
  skeleton?: () => ReactNode;
}

export interface DataTableAction {
  label: string;
  icon: LucideIcon;
  variant?: "outline" | "destructive";
  disabled?: boolean;
  hint?: boolean;
  onClick: () => void;
}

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

function Spacer({ height, span }: { height: number; span: number }) {
  if (height <= 0) return null;
  return (
    <tr aria-hidden style={{ height }}>
      <td colSpan={span} className="p-0" />
    </tr>
  );
}

function ActionButton({ action }: { action: DataTableAction }) {
  const button = (
    <Button
      variant={action.variant ?? "outline"}
      size="sm"
      aria-label={action.label}
      disabled={action.disabled}
      onClick={action.onClick}
    >
      <action.icon />
    </Button>
  );
  if (action.hint === false) return button;

  return (
    <Hint text={action.label} side="top">
      {action.disabled ? (
        <span data-row-action className="inline-flex">
          {button}
        </span>
      ) : (
        button
      )}
    </Hint>
  );
}

function edgeStyleOf(
  index: number,
  count: number,
  hasActions: boolean,
  edgePadding: number,
): CSSProperties | undefined {
  const first = index === 0;
  const last = !hasActions && index === count - 1;
  if (!first && !last) return undefined;
  return {
    paddingLeft: first ? edgePadding : undefined,
    paddingRight: last ? edgePadding : undefined,
  };
}

const CELL_CLASSES = new WeakMap<object, string>();

function cellClassesOf<T>(column: DataTableColumn<T>) {
  const known = CELL_CLASSES.get(column);
  if (known !== undefined) return known;
  const classes = cn(
    "overflow-hidden px-4",
    ALIGN_CLASSES[column.align ?? "left"],
    column.cellClassName,
  );
  CELL_CLASSES.set(column, classes);
  return classes;
}

const ROW_CLASSES =
  "group/art focus-visible:outline-ring focus-visible:outline-2 focus-visible:-outline-offset-2";

function rowClassesOf(clickable: boolean, extra: string | undefined) {
  if (!clickable && !extra) return ROW_CLASSES;
  return cn(ROW_CLASSES, clickable && "cursor-pointer", extra);
}

interface DataTableRowProps<T> {
  rowKey: string | number;
  row: T;
  index: number;
  columns: DataTableColumn<T>[];
  edgePadding: number;
  actions?: (row: T) => DataTableAction[];
  rowClassName?: (row: T) => string | undefined;
  rowHeight?: number;
  onRowClick?: (row: T) => void;
  onRowContextMenu?: (row: T, event: MouseEvent<HTMLTableRowElement>) => void;
}

function DataTableRowInner<T>({
  rowKey,
  row,
  index,
  columns,
  edgePadding,
  actions,
  rowClassName,
  rowHeight,
  onRowClick,
  onRowContextMenu,
}: DataTableRowProps<T>) {
  const hasActions = Boolean(actions);

  function handleRowClick(event: MouseEvent<HTMLTableRowElement>) {
    const target = event.target as Element;
    if (!event.currentTarget.contains(target)) return;
    if (target.closest(INTERACTIVE_SELECTOR)) return;
    onRowClick?.(row);
  }

  function handleRowKeyDown(event: KeyboardEvent<HTMLTableRowElement>) {
    if (event.target !== event.currentTarget) return;
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      onRowClick?.(row);
      return;
    }
    if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
    event.preventDefault();
    const forward = event.key === "ArrowDown";
    let sibling = forward
      ? event.currentTarget.nextElementSibling
      : event.currentTarget.previousElementSibling;
    while (sibling && !sibling.hasAttribute("data-row-key")) {
      sibling = forward
        ? sibling.nextElementSibling
        : sibling.previousElementSibling;
    }
    (sibling as HTMLElement | null)?.focus();
  }

  return (
    <TableRow
      data-row-key={rowKey}
      style={rowHeight ? { height: rowHeight } : undefined}
      tabIndex={onRowClick ? 0 : undefined}
      className={rowClassesOf(Boolean(onRowClick), rowClassName?.(row))}
      onClick={onRowClick ? handleRowClick : undefined}
      onKeyDown={onRowClick ? handleRowKeyDown : undefined}
      onContextMenu={
        onRowContextMenu ? (event) => onRowContextMenu(row, event) : undefined
      }
    >
      {columns.map((column, position) => {
        const content = column.render(row, index);
        const empty = content == null || content === "" || content === false;
        return (
          <TableCell
            key={column.key}
            style={edgeStyleOf(
              position,
              columns.length,
              hasActions,
              edgePadding,
            )}
            className={cellClassesOf(column)}
          >
            {empty ? <span className="text-muted-foreground">-</span> : content}
          </TableCell>
        );
      })}
      {actions && (
        <TableCell style={{ paddingRight: edgePadding }} className="px-4">
          <div className="flex justify-end gap-2">
            {actions(row).map((action) => (
              <ActionButton key={action.label} action={action} />
            ))}
          </div>
        </TableCell>
      )}
    </TableRow>
  );
}

const DataTableRow = memo(DataTableRowInner) as typeof DataTableRowInner;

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
  const actionsStyle = { paddingRight: edgePadding };
  const edgeStyle = (index: number) =>
    edgeStyleOf(index, columns.length, hasActions, edgePadding);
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
  const cellClasses = (column: DataTableColumn<T>) => cellClassesOf(column);

  return (
    <div className="@container" style={{ minWidth }}>
      <table className="w-full table-fixed caption-bottom text-sm">
        <colgroup>
          {columns.map((column, index) => (
            <col key={column.key} style={{ width: widths[index] }} />
          ))}
          {hasActions && <col style={{ width: actionsWidth }} />}
        </colgroup>
        <TableHeader className={headerClassName ?? "bg-sidebar-accent/50"}>
          <TableRow>
            {columns.map((column, index) => (
              <TableHead
                key={column.key}
                style={edgeStyle(index)}
                className={cn(
                  "px-4",
                  ALIGN_CLASSES[column.align ?? "left"],
                  headCellClassName,
                  column.headClassName,
                )}
              >
                {column.header}
              </TableHead>
            ))}
            {hasActions && (
              <TableHead
                style={actionsStyle}
                className={cn("px-4", headCellClassName)}
              >
                <span className="sr-only">Actions</span>
              </TableHead>
            )}
          </TableRow>
        </TableHeader>
        <TableBody>
          {loading &&
            Array.from({ length: loadingRows }, (_, index) => (
              <TableRow
                key={index}
                style={rowHeight ? { height: rowHeight } : undefined}
              >
                {columns.map((column, position) => (
                  <TableCell
                    key={column.key}
                    style={edgeStyle(position)}
                    className={cellClasses(column)}
                  >
                    {column.skeleton ? (
                      column.skeleton()
                    ) : (
                      <div
                        className={cn(
                          "flex h-5 items-center",
                          column.align === "right" && "justify-end",
                          column.align === "center" && "justify-center",
                        )}
                      >
                        <Skeleton className="h-4 w-3/5 max-w-32" />
                      </div>
                    )}
                  </TableCell>
                ))}
                {hasActions && (
                  <TableCell style={actionsStyle} className="px-4">
                    <div className="flex justify-end gap-2">
                      {Array.from({ length: actionSlots }, (_, slot) => (
                        <Skeleton
                          key={slot}
                          className="h-8"
                          style={{ width: ACTION_BUTTON_WIDTH }}
                        />
                      ))}
                    </div>
                  </TableCell>
                )}
              </TableRow>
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
