import {
  createContext,
  memo,
  useContext,
  useDeferredValue,
  type CSSProperties,
  type KeyboardEvent,
  type MouseEvent,
  type ReactNode,
  type RefObject,
} from "react";
import {
  Button,
  cn,
  Skeleton,
  TableCell,
  TableHead,
  TableRow,
} from "@createrington/ui";
import type { LucideIcon } from "lucide-react";
import { useVirtualRows } from "@/hooks/use-virtual-rows";
import { Hint } from "@/components/ui/hint";

export const ACTION_BUTTON_WIDTH = 38;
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
  late?: boolean;
  render: (row: T, index: number) => ReactNode;
  skeleton?: () => ReactNode;
}

export interface RowWindow {
  scroller: RefObject<HTMLDivElement | null>;
  rowHeight: number;
  headerHeight: number;
  overscan: number;
}

export interface DataTableAction {
  label: string;
  icon: LucideIcon;
  tone?: "destructive";
  disabled?: boolean;
  hint?: boolean;
  onClick: () => void;
}

const Moving = createContext(false);

function Late({ children }: { children: ReactNode }) {
  const moving = useContext(Moving);
  const settled = useDeferredValue(true, !moving);
  return settled ? children : null;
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
      variant="outline"
      tone={action.tone}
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

const ROW_CLASSES = "group/art focus-ring-inset";

function rowClassesOf(clickable: boolean, extra: string | undefined) {
  if (!clickable && !extra) return ROW_CLASSES;
  return cn(ROW_CLASSES, clickable && "cursor-pointer", extra);
}

interface DataTableHeadRowProps<T> {
  columns: DataTableColumn<T>[];
  hasActions: boolean;
  edgePadding: number;
  headCellClassName?: string;
}

export function DataTableHeadRow<T>({
  columns,
  hasActions,
  edgePadding,
  headCellClassName,
}: DataTableHeadRowProps<T>) {
  return (
    <TableRow>
      {columns.map((column, index) => (
        <TableHead
          key={column.key}
          style={edgeStyleOf(index, columns.length, hasActions, edgePadding)}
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
          style={{ paddingRight: edgePadding }}
          className={cn("px-4", headCellClassName)}
        >
          <span className="sr-only">Actions</span>
        </TableHead>
      )}
    </TableRow>
  );
}

interface DataTableLoadingRowProps<T> {
  columns: DataTableColumn<T>[];
  hasActions: boolean;
  actionSlots: number;
  edgePadding: number;
  rowHeight?: number;
}

export function DataTableLoadingRow<T>({
  columns,
  hasActions,
  actionSlots,
  edgePadding,
  rowHeight,
}: DataTableLoadingRowProps<T>) {
  return (
    <TableRow style={rowHeight ? { height: rowHeight } : undefined}>
      {columns.map((column, position) => (
        <TableCell
          key={column.key}
          style={edgeStyleOf(position, columns.length, hasActions, edgePadding)}
          className={cellClassesOf(column)}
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
        <TableCell style={{ paddingRight: edgePadding }} className="px-4">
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
  );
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
            {empty ? (
              <span className="text-muted-foreground">-</span>
            ) : column.late ? (
              <Late>{content}</Late>
            ) : (
              content
            )}
          </TableCell>
        );
      })}
      {actions && (
        <TableCell style={{ paddingRight: edgePadding }} className="px-4">
          <div className="flex justify-end gap-2">
            <Late>
              {actions(row).map((action) => (
                <ActionButton key={action.label} action={action} />
              ))}
            </Late>
          </div>
        </TableCell>
      )}
    </TableRow>
  );
}

const DataTableRow = memo(DataTableRowInner) as typeof DataTableRowInner;

interface RowsProps<T> extends Omit<
  DataTableRowProps<T>,
  "rowKey" | "row" | "index"
> {
  rows: T[];
  firstIndex?: number;
  rowKey: (row: T) => string | number;
}

export function Rows<T>({
  rows,
  firstIndex = 0,
  rowKey,
  ...shared
}: RowsProps<T>) {
  return rows.map((row, position) => {
    const key = rowKey(row);
    return (
      <DataTableRow
        key={key}
        rowKey={key}
        row={row}
        index={firstIndex + position}
        {...shared}
      />
    );
  });
}

interface WindowedRowsProps<T> extends Omit<
  RowsProps<T>,
  "firstIndex" | "rowHeight"
> {
  windowed: RowWindow;
  span: number;
}

export function WindowedRows<T>({
  windowed,
  span,
  rows,
  ...shared
}: WindowedRowsProps<T>) {
  const { start, end, spacers, moving } = useVirtualRows(
    windowed.scroller,
    rows.length,
    windowed,
  );

  return (
    <Moving value={moving}>
      <Spacer height={spacers.before} span={span} />
      <Rows
        rows={rows.slice(start, end)}
        firstIndex={start}
        rowHeight={windowed.rowHeight}
        {...shared}
      />
      <Spacer height={spacers.after} span={span} />
    </Moving>
  );
}
