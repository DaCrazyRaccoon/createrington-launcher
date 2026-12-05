import { useCallback, useMemo } from "react";
import { t } from "@lingui/core/macro";
import { cn, Skeleton, Spinner } from "@createrington/ui";
import { ArrowUp } from "lucide-react";
import type { ContentActions } from "@/pages/modpack/contents/hooks/use-content-actions";
import type { ContentUpdatesByPath } from "@/pages/modpack/contents/hooks/use-content-updates";
import {
  detailProjectOf,
  isCustom,
  siteOf,
  updateLabel,
  versionOf,
  type ContentRow,
  type ContentUpdateRow,
} from "@/lib/contents";
import { ContentIcon, PackageTile, SitePill } from "@/components/content-tiles";
import {
  DataTable,
  type DataTableColumn,
  type RowWindow,
} from "@/components/ui/data-table";
import { Pill } from "@/components/ui/pill";
import { ContentRowControls } from "@/pages/modpack/contents/components/content-row-controls";

const LOADING_ROWS = 8;
const CONTROLS_WIDTH = 114;

function NameCell({ item }: { item: ContentRow }) {
  const site = siteOf(item);
  if (!site) {
    return (
      <div className="flex min-w-0 items-center gap-3">
        <PackageTile />
        <div className="flex h-9 min-w-0 flex-col justify-center">
          <span className="truncate font-medium">{item.name}</span>
        </div>
      </div>
    );
  }
  return (
    <div className="flex min-w-0 items-center gap-3">
      <ContentIcon
        key={item.iconUrl ?? item.logoUrl ?? ""}
        sources={[item.iconUrl, item.logoUrl]}
      />
      <div className="flex min-w-0 flex-col">
        <span className="truncate font-medium">{item.title}</span>
        <span className="text-muted-foreground flex h-5 min-w-0 items-center gap-1.5 text-xs">
          <SitePill site={site} />
          {item.author && <span className="truncate">{item.author}</span>}
        </span>
      </div>
    </div>
  );
}

function VersionCell({
  item,
  update,
  updating,
}: {
  item: ContentRow;
  update: ContentUpdateRow | undefined;
  updating: boolean;
}) {
  if (updating) {
    return (
      <span className="text-muted-foreground flex items-center gap-1.5">
        <Spinner className="size-3.5 shrink-0" />
        {t`Updating`}
      </span>
    );
  }
  const version = versionOf(item);
  if (!version && !update) return null;
  return (
    <div className="flex min-w-0 items-center gap-2">
      <span
        className={
          version ? "min-w-0 truncate" : "text-muted-foreground shrink-0"
        }
      >
        {version ?? "-"}
      </span>
      {update && (
        <span className="text-primary flex min-w-0 items-center gap-0.5">
          <ArrowUp className="size-3.5 shrink-0" />
          <span className="truncate">{updateLabel(update, item.name)}</span>
        </span>
      )}
    </div>
  );
}

function OriginCell({ item }: { item: ContentRow }) {
  if (!isCustom(item)) {
    return (
      <span className="text-muted-foreground">
        {t({
          message: "Modpack",
          context: "Content origin",
          comment: "This content came with the modpack",
        })}
      </span>
    );
  }
  return (
    <Pill tone="primary">
      {t({
        message: "Custom",
        context: "Content origin",
        comment: "The player added this content, the modpack did not bring it",
      })}
    </Pill>
  );
}

interface ContentTableProps {
  rows: ContentRow[];
  loading: boolean;
  windowed: RowWindow;
  rowKeyOf: (item: ContentRow) => string;
  updates: ContentUpdatesByPath;
  actions: ContentActions;
  blocked: boolean;
  managed: boolean;
  onOpen: (item: ContentRow) => void;
}

export function ContentTable({
  rows,
  loading,
  windowed,
  rowKeyOf,
  updates,
  actions,
  blocked,
  managed,
  onOpen,
}: ContentTableProps) {
  const { switched, updating, removing, switchOn, update, askDelete } = actions;

  const columns = useMemo<DataTableColumn<ContentRow>[]>(() => {
    const shown: DataTableColumn<ContentRow>[] = [
      {
        key: "name",
        header: t`Name`,
        width: 240,
        grow: 3,
        render: (item) => <NameCell item={item} />,
        skeleton: () => (
          <div className="flex items-center gap-3">
            <Skeleton className="size-7 shrink-0 rounded-md" />
            <div className="flex flex-col gap-1.5">
              <Skeleton className="h-3.5 w-36" />
              <Skeleton className="h-3 w-24" />
            </div>
          </div>
        ),
      },
      {
        key: "version",
        header: t`Version`,
        width: 180,
        grow: 2,
        render: (item) => (
          <VersionCell
            item={item}
            update={updates.get(rowKeyOf(item))}
            updating={updating.has(rowKeyOf(item))}
          />
        ),
      },
      {
        key: "origin",
        header: t`Origin`,
        width: 120,
        grow: 1,
        render: (item) => <OriginCell item={item} />,
      },
    ];
    if (managed) {
      shown.push({
        key: "controls",
        header: <span className="sr-only">{t`Actions`}</span>,
        width: CONTROLS_WIDTH,
        grow: 0,
        align: "right",
        cellClassName: "overflow-visible",
        late: true,
        render: (item) => {
          const key = rowKeyOf(item);
          return (
            <ContentRowControls
              item={item}
              enabled={switched.get(key) ?? item.enabled}
              update={updates.get(key)}
              blocked={blocked || updating.has(key) || removing.has(key)}
              onSwitch={switchOn}
              onUpdate={update}
              onDelete={askDelete}
            />
          );
        },
      });
    }
    return shown;
  }, [
    updates,
    switched,
    updating,
    removing,
    rowKeyOf,
    blocked,
    managed,
    switchOn,
    update,
    askDelete,
  ]);

  const rowClass = useCallback(
    (item: ContentRow) =>
      cn(
        !(switched.get(rowKeyOf(item)) ?? item.enabled) && "opacity-60",
        !detailProjectOf(item) && "cursor-default",
      ),
    [switched, rowKeyOf],
  );

  return (
    <DataTable
      columns={columns}
      rows={rows}
      rowKey={rowKeyOf}
      rowClassName={rowClass}
      onRowClick={onOpen}
      windowed={windowed}
      stickyHead
      loading={loading}
      loadingRows={LOADING_ROWS}
    />
  );
}
