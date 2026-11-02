import { useCallback, useMemo, useRef, useState, type ReactNode } from "react";
import {
  Badge,
  Button,
  cn,
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
  Input,
  Skeleton,
  Switch,
  Tabs,
} from "@createrington/ui";
import {
  ArrowUp,
  Download,
  Ellipsis,
  FileUp,
  LoaderCircle,
  Plus,
  Search,
  Trash2,
  X,
} from "lucide-react";
import type { ContentActions } from "@/pages/modpack/contents/hooks/use-content-actions";
import type { ContentUpdatesByPath } from "@/pages/modpack/contents/hooks/use-content-updates";
import type { Contents } from "@/pages/modpack/contents/hooks/use-contents";
import type { MainAction } from "@/hooks/use-main-action";
import { useRowWindow } from "@/hooks/use-row-window";
import {
  contentKey,
  detailProjectOf,
  displayName,
  isCustom,
  isReplaceable,
  KIND_OF_FOLDER,
  matches,
  siteOf,
  updateLabel,
  versionOf,
  type ContentRow,
  type ContentUpdateRow,
  type PackFolder,
} from "@/lib/contents";
import type { CurseforgeAccess } from "@/lib/curseforge";
import {
  AddContentDialog,
  type DroppedFiles,
} from "@/pages/modpack/contents/components/AddContentDialog";
import { useFileDrop } from "@/pages/modpack/contents/hooks/use-file-drop";
import { ContentIcon, PackageTile, SitePill } from "@/components/content-tiles";
import { ContentDetailDialog } from "@/pages/modpack/contents/components/ContentDetailDialog";
import {
  DataTable,
  DataTableScroller,
  type DataTableColumn,
} from "@/components/ui/data-table";
import { DeleteContentDialog } from "@/pages/modpack/contents/components/DeleteContentDialog";
import { ManualDownloadDialog } from "@/pages/modpack/contents/components/ManualDownloadDialog";
import { DestructiveButton } from "@/components/ui/destructive-button";
import { Notice } from "@/components/ui/notice";
import { TitledPage } from "@/components/page-frame";
import { UnderlineTab, UnderlineTabsList } from "@/components/ui/tabs";

interface ContentsPageProps {
  instance: string;
  contents: Contents;
  updates: ContentUpdatesByPath;
  actions: ContentActions;
  action: Pick<MainAction, "contentLocked" | "joinContent">;
  managed: boolean;
  curseforge: CurseforgeAccess | null;
  notice: ReactNode;
  onOpenSettings: () => void;
}

type Kind = "all" | PackFolder;

const TABS: { id: Kind; label: string }[] = [
  { id: "all", label: "All" },
  { id: "mods", label: "Mods" },
  { id: "resourcepacks", label: "Resource packs" },
  { id: "shaderpacks", label: "Shaders" },
];

const EDGE_PADDING = 24;
const LOADING_ROWS = 8;
const ROW_HEIGHT = 53;
const ROW_SIZES = { rowHeight: ROW_HEIGHT, headerHeight: 40, overscan: 8 };
const CONTROLS_WIDTH = 114;

const TABS_SLOT =
  "order-2 h-10 basis-full justify-start @min-[830px]:order-none @min-[830px]:ml-7 @min-[830px]:h-13 @min-[830px]:basis-auto";
const TOOLS_SLOT =
  "order-1 ml-7 flex h-13 flex-1 items-center gap-3 @min-[830px]:order-none @min-[830px]:ml-0 @min-[830px]:flex-none";

const HEAD_CELL =
  "sticky top-0 z-10 bg-[color-mix(in_oklab,var(--muted)_50%,var(--card))] shadow-[inset_0_-1px_0_var(--border)]";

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
        <span className="text-muted-foreground flex h-4 min-w-0 items-center gap-1.5 text-xs">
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
        <LoaderCircle className="size-3.5 shrink-0 animate-spin" />
        Updating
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
    return <span className="text-muted-foreground">Modpack</span>;
  }
  return (
    <Badge
      variant="outline"
      className="border-primary/30 bg-primary/15 text-primary"
    >
      Custom
    </Badge>
  );
}

interface RowControlsProps {
  item: ContentRow;
  enabled: boolean;
  update: ContentUpdateRow | undefined;
  blocked: boolean;
  onSwitch: ContentActions["switchOn"];
  onUpdate: ContentActions["update"];
  onDelete: ContentActions["askDelete"];
}

function RowControls({
  item,
  enabled,
  update,
  blocked,
  onSwitch,
  onUpdate,
  onDelete,
}: RowControlsProps) {
  const label = displayName(item);

  return (
    <span className="inline-flex items-center gap-2">
      <Switch
        checked={enabled}
        disabled={blocked}
        className="disabled:cursor-default"
        aria-label={`${label} enabled`}
        onCheckedChange={(on) => onSwitch(item, on)}
      />
      <span className="flex w-9.5 justify-center">
        {update ? (
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button
                variant="ghost"
                size="icon-sm"
                aria-label={`Actions for ${label}`}
                disabled={blocked}
              >
                <Ellipsis />
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end" className="min-w-44">
              <DropdownMenuItem onSelect={() => onUpdate(item, update)}>
                <Download />
                Update to {updateLabel(update, item.name)}
              </DropdownMenuItem>
              <DropdownMenuSeparator />
              <DropdownMenuItem
                variant="destructive"
                onSelect={() => onDelete(item)}
              >
                <Trash2 />
                Delete
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        ) : (
          <DestructiveButton
            size="sm"
            aria-label={`Delete ${label}`}
            disabled={blocked}
            onClick={() => onDelete(item)}
          >
            <Trash2 />
          </DestructiveButton>
        )}
      </span>
    </span>
  );
}

export function ContentsPage({
  instance,
  contents,
  updates,
  actions,
  action,
  managed,
  curseforge,
  notice,
  onOpenSettings,
}: ContentsPageProps) {
  const [tab, setTab] = useState<Kind>("all");
  const [search, setSearch] = useState("");
  const [adding, setAdding] = useState(false);
  const [dropped, setDropped] = useState<DroppedFiles | null>(null);
  const [detail, setDetail] = useState<ContentRow | null>(null);
  const scroller = useRef<HTMLDivElement>(null);
  const searchInput = useRef<HTMLInputElement>(null);
  const blocked = action.contentLocked;
  const { switched, updating, removing, switchOn, update, askDelete } = actions;
  const twins = contents.twins;
  const rowKeyOf = useCallback(
    (item: ContentRow) => contentKey(item.path, twins),
    [twins],
  );

  const counts = TABS.map(({ id }) =>
    id === "all"
      ? contents.items.length
      : contents.items.filter((item) => item.folder === id).length,
  );
  const shown = contents.items.filter(
    (item) => (tab === "all" || item.folder === tab) && matches(item, search),
  );
  const range = useRowWindow(scroller, shown.length, ROW_SIZES);
  const start = Math.min(range.start, shown.length);
  const end = Math.min(range.end, shown.length);
  const spacers = {
    before: start * ROW_HEIGHT,
    after: (shown.length - end) * ROW_HEIGHT,
  };
  const takesDrops =
    managed &&
    !contents.loading &&
    !contents.failed &&
    detail === null &&
    actions.deletion === null &&
    actions.manual === null;
  const dragging = useFileDrop(takesDrops, (paths) => {
    setDropped((now) => ({ paths, turn: (now?.turn ?? 0) + 1 }));
    setAdding(true);
  });
  const byPath = useMemo(
    () => new Map(contents.items.map((item) => [item.path, item])),
    [contents.items],
  );

  const columns = useMemo<DataTableColumn<ContentRow>[]>(() => {
    const shown: DataTableColumn<ContentRow>[] = [
      {
        key: "name",
        header: "Name",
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
        header: "Version",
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
        header: "Origin",
        width: 120,
        grow: 1,
        render: (item) => <OriginCell item={item} />,
      },
    ];
    if (managed) {
      shown.push({
        key: "controls",
        header: <span className="sr-only">Actions</span>,
        width: CONTROLS_WIDTH,
        grow: 0,
        align: "right",
        cellClassName: "overflow-visible",
        render: (item) => {
          const key = rowKeyOf(item);
          return (
            <RowControls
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

  const openDetail = useCallback((item: ContentRow) => {
    if (detailProjectOf(item)) setDetail(item);
  }, []);

  const detailProject = detail && detailProjectOf(detail);
  const shownDetail =
    detail &&
    (contents.items.find((item) => {
      const project = detailProjectOf(item);
      return (
        project !== null &&
        detailProject !== null &&
        project.source === detailProject.source &&
        project.id === detailProject.id
      );
    }) ??
      detail);

  function changeTab(next: string) {
    setTab(next as Kind);
    scroller.current?.scrollTo({ top: 0 });
  }

  function changeSearch(next: string) {
    setSearch(next);
    scroller.current?.scrollTo({ top: 0 });
  }

  const shownNotice = actions.failure ? (
    <Notice title={actions.failure}>
      <Button variant="outline" size="sm" onClick={actions.dismissFailure}>
        Dismiss
      </Button>
    </Notice>
  ) : (
    notice
  );

  return (
    <Tabs value={tab} className="contents" onValueChange={changeTab}>
      <TitledPage
        wraps
        header={
          <>
            <h1 className="text-base font-semibold">Contents</h1>
            <UnderlineTabsList className={TABS_SLOT}>
              {TABS.map(({ id, label }, index) => (
                <UnderlineTab key={id} value={id}>
                  {label}
                  {!contents.loading && (
                    <span className="text-muted-foreground font-normal tabular-nums">
                      ({counts[index]})
                    </span>
                  )}
                </UnderlineTab>
              ))}
            </UnderlineTabsList>
            <div className="hidden flex-1 @min-[830px]:block" />
            <div className={TOOLS_SLOT}>
              <div className="relative flex-1">
                <Search className="text-muted-foreground pointer-events-none absolute top-1/2 left-2.5 size-4 -translate-y-1/2" />
                <Input
                  ref={searchInput}
                  value={search}
                  placeholder="Search"
                  aria-label="Search the contents"
                  className="h-8 w-full pr-8 pl-8 @min-[830px]:w-55"
                  onChange={(event) => changeSearch(event.target.value)}
                />
                {search && (
                  <Button
                    type="button"
                    variant="ghost"
                    size="icon-xs"
                    aria-label="Clear search"
                    className="text-muted-foreground hover:text-foreground absolute top-1/2 right-1 -translate-y-1/2 hover:bg-transparent dark:hover:bg-transparent"
                    onClick={() => {
                      changeSearch("");
                      searchInput.current?.focus();
                    }}
                  >
                    <X />
                  </Button>
                )}
              </div>
              {managed && (
                <Button
                  variant="outline"
                  size="sm"
                  disabled={contents.loading || contents.failed}
                  onClick={() => setAdding(true)}
                >
                  <Plus />
                  Add
                </Button>
              )}
            </div>
          </>
        }
        notice={shownNotice}
      >
        <section aria-label="Contents" className="relative flex min-h-0 flex-1">
          <div className="bg-card border-border flex min-w-0 flex-1 flex-col overflow-hidden border-t">
            {contents.stale && (
              <div className="border-border text-muted-foreground flex shrink-0 items-center justify-between gap-4 border-b px-6 py-2 text-[13px]">
                <span>
                  The list could not be refreshed and shows what it held before.
                </span>
                <Button variant="outline" size="sm" onClick={contents.retry}>
                  Try again
                </Button>
              </div>
            )}
            <DataTableScroller ref={scroller}>
              {contents.failed ? (
                <div className="text-destructive flex flex-col items-center gap-3 px-4 py-8 text-center">
                  <p>The contents could not be read.</p>
                  <Button
                    variant="outline"
                    size="sm"
                    className="mb-1"
                    onClick={contents.retry}
                  >
                    Try again
                  </Button>
                </div>
              ) : !contents.loading && contents.items.length === 0 ? (
                <p className="text-muted-foreground px-4 py-8 text-center">
                  Nothing is installed yet.
                </p>
              ) : !contents.loading && shown.length === 0 ? (
                <p className="text-muted-foreground px-4 py-8 text-center">
                  Nothing matches.
                </p>
              ) : (
                <DataTable
                  columns={columns}
                  rows={shown.slice(start, end)}
                  rowKey={rowKeyOf}
                  rowClassName={rowClass}
                  onRowClick={openDetail}
                  spacers={spacers}
                  firstIndex={start}
                  rowHeight={ROW_HEIGHT}
                  edgePadding={EDGE_PADDING}
                  headerClassName="[&_tr]:border-b-0"
                  headCellClassName={HEAD_CELL}
                  loading={contents.loading}
                  loadingRows={LOADING_ROWS}
                />
              )}
            </DataTableScroller>
          </div>
          {dragging && !adding && (
            <div className="border-primary bg-background/80 text-foreground pointer-events-none absolute inset-3 z-20 flex flex-col items-center justify-center gap-2.5 rounded-lg border border-dashed">
              <FileUp className="text-primary size-9" />
              <span className="font-medium">
                Drop to add mods, resource packs or shaders
              </span>
            </div>
          )}
        </section>
      </TitledPage>
      <DeleteContentDialog
        deletion={actions.deletion}
        itemAt={(path) => byPath.get(path)}
        onToggle={actions.toggleChosen}
        onCancel={actions.cancelDelete}
        onConfirm={actions.confirmDelete}
      />
      <AddContentDialog
        instance={instance}
        kind={tab === "all" ? "mod" : KIND_OF_FOLDER[tab]}
        open={adding && managed}
        dropped={dropped}
        dragging={dragging}
        blocked={blocked}
        curseforge={curseforge}
        contents={contents.items}
        track={actions.track}
        onInstallStart={action.joinContent}
        onLostFailure={actions.reportFailure}
        onReload={contents.reload}
        onClose={() => {
          setAdding(false);
          setDropped(null);
        }}
        onOpenSettings={() => {
          setAdding(false);
          setDropped(null);
          onOpenSettings();
        }}
      />
      <ContentDetailDialog
        instance={instance}
        item={shownDetail}
        blocked={blocked}
        readOnly={
          !managed || (shownDetail !== null && !isReplaceable(shownDetail))
        }
        installing={shownDetail !== null && updating.has(rowKeyOf(shownDetail))}
        failure={actions.failure}
        refreshKey={contents.items}
        onInstall={(item, file) =>
          update(item, {
            source: file.source,
            fileId: file.id,
            fileName: file.fileName,
            manual: !file.download.url,
          })
        }
        onDismissFailure={actions.dismissFailure}
        onClose={() => setDetail(null)}
      />
      <ManualDownloadDialog
        instance={instance}
        plan={actions.manual}
        blocked={blocked}
        onClose={actions.closeManual}
      />
    </Tabs>
  );
}
