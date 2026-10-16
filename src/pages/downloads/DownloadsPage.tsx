import { useCallback, useMemo, useRef, useState, type ReactNode } from "react";
import {
  Button,
  Checkbox,
  Progress,
  Tabs,
  TabsList,
  TabsTrigger,
} from "@createrington/ui";
import { Trash2, X } from "lucide-react";
import type { Downloads } from "@/hooks/use-downloads";
import { useRowWindow } from "@/hooks/use-row-window";
import { useToday } from "@/hooks/use-today";
import {
  detailOf,
  finishedLabel,
  KIND_LABELS,
  reasonOf,
  type ActiveDownload,
  type DownloadEntry,
  type DownloadKind,
} from "@/lib/downloads";
import { megabytes, percent } from "@/lib/mainAction";
import {
  DataTable,
  DataTableScroller,
  type DataTableAction,
  type DataTableColumn,
} from "@/components/ui/data-table";
import { DownloadIcon, StatusBadge } from "@/components/download-tiles";
import { TitledPage } from "@/components/page-frame";
import { SelectionBar } from "@/components/ui/selection-bar";

type Tab = "progress" | "completed";

const TABS: { id: Tab; label: string }[] = [
  { id: "progress", label: "In progress" },
  { id: "completed", label: "Completed" },
];

const EDGE_PADDING = 24;
const LOADING_ROWS = 8;
const ROW_HEIGHT = 53;
const ROW_SIZES = { rowHeight: ROW_HEIGHT, headerHeight: 40, overscan: 8 };
const NONE_SELECTED: ReadonlySet<number> = new Set();

const HEAD_CELL =
  "sticky top-0 z-10 bg-[color-mix(in_oklab,var(--muted)_50%,var(--card))] shadow-[inset_0_-1px_0_var(--border)]";

const SOME_SELECTED =
  "data-[state=indeterminate]:border-primary data-[state=indeterminate]:bg-primary dark:data-[state=indeterminate]:bg-primary data-[state=indeterminate]:text-primary-foreground relative data-[state=indeterminate]:after:absolute data-[state=indeterminate]:after:inset-x-[3px] data-[state=indeterminate]:after:top-1/2 data-[state=indeterminate]:after:h-0.5 data-[state=indeterminate]:after:-translate-y-1/2 data-[state=indeterminate]:after:rounded-full data-[state=indeterminate]:after:bg-current data-[state=indeterminate]:[&_svg]:hidden";

interface NameCellProps {
  kind: DownloadKind;
  iconUrl: string | null;
  name: string;
  detail: string;
  packIcon: string;
}

function NameCell({ kind, iconUrl, name, detail, packIcon }: NameCellProps) {
  return (
    <div className="flex min-w-0 items-center gap-3">
      <DownloadIcon kind={kind} iconUrl={iconUrl} packIcon={packIcon} />
      <div className="flex min-w-0 flex-col">
        <span className="truncate font-medium">{name}</span>
        <span className="text-muted-foreground truncate text-xs leading-4">
          {detail}
        </span>
      </div>
    </div>
  );
}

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

function ProgressCell({ item }: { item: ActiveDownload }) {
  const { progress } = item;
  if (item.queued) {
    return <span className="text-muted-foreground">{progress.label}</span>;
  }
  return (
    <div className="min-w-0">
      <div className="mb-1.5 flex justify-between gap-3 text-xs">
        <span className="truncate">{progress.label}</span>
        {progress.total > 0 && (
          <span className="text-muted-foreground whitespace-nowrap tabular-nums">
            {megabytes(progress.done)} of {megabytes(progress.total)} MB
          </span>
        )}
      </div>
      <Progress value={percent(progress)} className="h-1.5" />
    </div>
  );
}

interface ActiveTableProps {
  active: ActiveDownload[];
  packIcon: string;
  onCancel: (instance: string) => void;
}

function ActiveTable({ active, packIcon, onCancel }: ActiveTableProps) {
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
            packIcon={packIcon}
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
    [packIcon],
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
        <p className="text-muted-foreground px-4 py-8 text-center">
          Nothing is downloading
        </p>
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

interface HistoryTableProps {
  downloads: Downloads;
  packIcon: string;
  selected: ReadonlySet<number>;
  chosen: number;
  onToggle: (id: number) => void;
  onToggleAll: () => void;
  onForget: (ids: number[]) => void;
}

function HistoryTable({
  downloads,
  packIcon,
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
        width: 52,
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
            packIcon={packIcon}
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
  }, [all, some, selected, packIcon, today, onToggle, onToggleAll]);

  const actions = useCallback(
    (entry: DownloadEntry): DataTableAction[] => [
      {
        label: "Delete",
        icon: Trash2,
        variant: "destructive",
        hint: false,
        onClick: () => onForget([entry.id]),
      },
    ],
    [onForget],
  );

  const rowClass = useCallback(
    (entry: DownloadEntry) =>
      selected.has(entry.id) ? "bg-primary/6 hover:bg-primary/8" : undefined,
    [selected],
  );

  return (
    <DataTableScroller
      ref={scroller}
      className={chosen > 0 ? "pb-18" : undefined}
    >
      {downloads.failed && history.length === 0 ? (
        <div className="text-destructive flex flex-col items-center gap-3 px-4 py-8 text-center">
          <p>The downloads could not be read.</p>
          <Button
            variant="outline"
            size="sm"
            className="mb-1"
            onClick={downloads.retry}
          >
            Try again
          </Button>
        </div>
      ) : !downloads.loading && history.length === 0 ? (
        <p className="text-muted-foreground px-4 py-8 text-center">
          No downloads yet
        </p>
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

interface DownloadsPageProps {
  downloads: Downloads;
  packIcon: string;
  notice: ReactNode;
}

export function DownloadsPage({
  downloads,
  packIcon,
  notice,
}: DownloadsPageProps) {
  const [tab, setTab] = useState<Tab>(() =>
    downloads.active.length > 0 ? "progress" : "completed",
  );
  const [selected, setSelected] = useState(NONE_SELECTED);
  const { history, forget } = downloads;
  const chosen = useMemo(
    () =>
      history
        .filter((entry) => selected.has(entry.id))
        .map((entry) => entry.id),
    [history, selected],
  );
  const counts: Record<Tab, number | null> = {
    progress: downloads.active.length,
    completed: downloads.loading ? null : history.length,
  };

  const toggle = useCallback((id: number) => {
    setSelected((now) => {
      const next = new Set(now);
      if (!next.delete(id)) next.add(id);
      return next;
    });
  }, []);

  const toggleAll = useCallback(() => {
    setSelected((now) => {
      const every = history.every((entry) => now.has(entry.id));
      return every ? NONE_SELECTED : new Set(history.map((entry) => entry.id));
    });
  }, [history]);

  const forgetThese = useCallback(
    (ids: number[]) => {
      forget(ids);
      setSelected((now) => {
        const next = new Set(now);
        ids.forEach((id) => next.delete(id));
        return next;
      });
    },
    [forget],
  );

  return (
    <Tabs
      value={tab}
      className="contents"
      onValueChange={(next) => setTab(next as Tab)}
    >
      <TitledPage
        header={
          <>
            <h1 className="text-base font-semibold">Downloads</h1>
            <TabsList className="ml-7 h-full gap-5 rounded-none bg-transparent p-0">
              {TABS.map(({ id, label }) => (
                <TabsTrigger
                  key={id}
                  value={id}
                  className="hover:text-foreground data-[state=active]:border-primary h-full gap-1.5 rounded-none border-b-2 border-transparent px-0.5 pt-0.5 pb-0 data-[state=active]:bg-transparent data-[state=active]:shadow-none"
                >
                  {label}
                  {counts[id] !== null && (
                    <span className="text-muted-foreground font-normal tabular-nums">
                      ({counts[id]})
                    </span>
                  )}
                </TabsTrigger>
              ))}
            </TabsList>
          </>
        }
        notice={notice}
      >
        <section
          aria-label="Downloads"
          className="relative flex min-h-0 flex-1"
        >
          <div className="bg-card border-border flex min-w-0 flex-1 flex-col overflow-hidden border-t">
            {tab === "progress" ? (
              <ActiveTable
                active={downloads.active}
                packIcon={packIcon}
                onCancel={downloads.cancel}
              />
            ) : (
              <HistoryTable
                downloads={downloads}
                packIcon={packIcon}
                selected={selected}
                chosen={chosen.length}
                onToggle={toggle}
                onToggleAll={toggleAll}
                onForget={forgetThese}
              />
            )}
          </div>
          {tab === "completed" && (
            <SelectionBar
              count={chosen.length}
              label="Selected downloads"
              onClear={() => setSelected(NONE_SELECTED)}
            >
              <Button
                variant="outline"
                size="sm"
                className="mb-1"
                onClick={() => forgetThese(chosen)}
              >
                <Trash2 />
                Delete
              </Button>
            </SelectionBar>
          )}
        </section>
      </TitledPage>
    </Tabs>
  );
}
