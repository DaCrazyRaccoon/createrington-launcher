import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
  type RefObject,
} from "react";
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
  TabsList,
  TabsTrigger,
} from "@createrington/ui";
import {
  ArrowUp,
  Download,
  Ellipsis,
  ExternalLink,
  LoaderCircle,
  Plus,
  Search,
  Trash2,
  X,
} from "lucide-react";
import type { ContentActions } from "../hooks/use-content-actions";
import type { ContentUpdatesByPath } from "../hooks/use-content-updates";
import type { Contents } from "../hooks/use-contents";
import type { MainAction } from "../hooks/use-main-action";
import {
  detailProjectOf,
  displayName,
  isCustom,
  matches,
  pathKey,
  SITE_LABELS,
  siteOf,
  twinKeys,
  updateLabel,
  versionOf,
  type ContentFolder,
  type ContentItem,
  type ContentUpdate,
} from "../lib/contents";
import { openLink } from "../lib/links";
import { AddContentDialog } from "./AddContentDialog";
import { ContentIcon, PackageTile, SitePill } from "./content-tiles";
import { ContentDetailDialog } from "./ContentDetailDialog";
import {
  DataTable,
  DataTableScroller,
  type DataTableColumn,
} from "./data-table";
import { DeleteContentDialog } from "./DeleteContentDialog";
import { Notice } from "./Notice";
import { TitledPage } from "./page-frame";

interface ContentsPageProps {
  instance: string;
  contents: Contents;
  updates: ContentUpdatesByPath;
  actions: ContentActions;
  action: Pick<MainAction, "contentLocked" | "joinContent">;
  managed: boolean;
  notice: ReactNode;
}

type Kind = "all" | ContentFolder;

const TABS: { id: Kind; label: string }[] = [
  { id: "all", label: "All" },
  { id: "mods", label: "Mods" },
  { id: "resourcepacks", label: "Resource packs" },
  { id: "shaderpacks", label: "Shaders" },
];

const EDGE_PADDING = 24;
const LOADING_ROWS = 8;
const ROW_HEIGHT = 53;
const HEADER_HEIGHT = 40;
const OVERSCAN_ROWS = 8;
const CONTROLS_WIDTH = 112;

const HEAD_CELL =
  "sticky top-0 z-10 bg-[color-mix(in_oklab,var(--muted)_50%,var(--card))] shadow-[inset_0_-1px_0_var(--border)]";

function NameCell({ item }: { item: ContentItem }) {
  const site = siteOf(item);
  if (!site) {
    return (
      <div className="flex min-w-0 items-center gap-3">
        <PackageTile />
        <div className="flex min-w-0 flex-col">
          <span className="truncate font-medium">{item.name}</span>
          <span className="h-4" />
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
  item: ContentItem;
  update: ContentUpdate | undefined;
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

function OriginCell({ item }: { item: ContentItem }) {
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
  item: ContentItem;
  enabled: boolean;
  update: ContentUpdate | undefined;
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
  const site = siteOf(item);
  const link = item.pageUrl && site ? { page: item.pageUrl, site } : null;
  const custom = isCustom(item);
  const hasMenu = Boolean(update || link || custom);
  const label = displayName(item);

  return (
    <span className="inline-flex items-center gap-1">
      <Switch
        checked={enabled}
        disabled={blocked}
        className="disabled:cursor-default"
        aria-label={`${label} enabled`}
        onCheckedChange={(on) => onSwitch(item, on)}
      />
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label={`Actions for ${label}`}
            disabled={blocked || !hasMenu}
          >
            <Ellipsis />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" className="min-w-44">
          {update && (
            <DropdownMenuItem onSelect={() => onUpdate(item, update)}>
              <Download />
              Update to {updateLabel(update, item.name)}
            </DropdownMenuItem>
          )}
          {link && (
            <DropdownMenuItem
              onSelect={() => {
                openLink(link.page).catch(() => undefined);
              }}
            >
              <ExternalLink />
              Open on {SITE_LABELS[link.site]}
            </DropdownMenuItem>
          )}
          {custom && (
            <>
              {(update || link) && <DropdownMenuSeparator />}
              <DropdownMenuItem
                variant="destructive"
                onSelect={() => onDelete(item)}
              >
                <Trash2 />
                Delete
              </DropdownMenuItem>
            </>
          )}
        </DropdownMenuContent>
      </DropdownMenu>
    </span>
  );
}

function useRowWindow(
  scroller: RefObject<HTMLDivElement | null>,
  count: number,
) {
  const [range, setRange] = useState({ start: 0, end: 0 });

  useEffect(() => {
    const element = scroller.current;
    if (!element) return;
    let frame = 0;
    const update = () => {
      frame = 0;
      const top = Math.max(0, element.scrollTop - HEADER_HEIGHT);
      const first = Math.floor(top / ROW_HEIGHT);
      const last = Math.ceil((top + element.clientHeight) / ROW_HEIGHT);
      const start = Math.max(0, first - OVERSCAN_ROWS);
      const end = Math.min(count, last + OVERSCAN_ROWS);
      setRange((previous) =>
        previous.start === start && previous.end === end
          ? previous
          : { start, end },
      );
    };
    const schedule = () => {
      if (!frame) frame = requestAnimationFrame(update);
    };
    update();
    element.addEventListener("scroll", schedule, { passive: true });
    const resize = new ResizeObserver(schedule);
    resize.observe(element);
    return () => {
      element.removeEventListener("scroll", schedule);
      resize.disconnect();
      if (frame) cancelAnimationFrame(frame);
    };
  }, [scroller, count]);

  return range;
}

export function ContentsPage({
  instance,
  contents,
  updates,
  actions,
  action,
  managed,
  notice,
}: ContentsPageProps) {
  const [tab, setTab] = useState<Kind>("all");
  const [search, setSearch] = useState("");
  const [adding, setAdding] = useState(false);
  const [detail, setDetail] = useState<ContentItem | null>(null);
  const scroller = useRef<HTMLDivElement>(null);
  const searchInput = useRef<HTMLInputElement>(null);
  const blocked = action.contentLocked;
  const { switched, updating, switchOn, update, askDelete } = actions;
  const twins = useMemo(() => twinKeys(contents.items), [contents.items]);
  const rowKeyOf = useCallback(
    (item: ContentItem) => {
      const key = pathKey(item.path);
      return twins.has(key) ? item.path : key;
    },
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
  const range = useRowWindow(scroller, shown.length);
  const start = Math.min(range.start, shown.length);
  const end = Math.min(range.end, shown.length);
  const spacers = {
    before: start * ROW_HEIGHT,
    after: (shown.length - end) * ROW_HEIGHT,
  };
  const byPath = useMemo(
    () => new Map(contents.items.map((item) => [item.path, item])),
    [contents.items],
  );

  const columns = useMemo<DataTableColumn<ContentItem>[]>(() => {
    const shown: DataTableColumn<ContentItem>[] = [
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
            update={updates.get(pathKey(item.path))}
            updating={updating.has(pathKey(item.path))}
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
        align: "right",
        cellClassName: "overflow-visible",
        render: (item) => {
          const key = pathKey(item.path);
          return (
            <RowControls
              item={item}
              enabled={switched.get(key) ?? item.enabled}
              update={updates.get(key)}
              blocked={blocked || updating.has(key)}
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
    blocked,
    managed,
    switchOn,
    update,
    askDelete,
  ]);

  const rowClass = useCallback(
    (item: ContentItem) =>
      cn(
        !(switched.get(pathKey(item.path)) ?? item.enabled) && "opacity-60",
        !detailProjectOf(item) && "cursor-default",
      ),
    [switched],
  );

  const openDetail = useCallback((item: ContentItem) => {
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
        header={
          <>
            <h1 className="text-base font-semibold">Contents</h1>
            <TabsList className="ml-7 h-full gap-5 rounded-none bg-transparent p-0">
              {TABS.map(({ id, label }, index) => (
                <TabsTrigger
                  key={id}
                  value={id}
                  className="hover:text-foreground data-[state=active]:border-primary h-full gap-1.5 rounded-none border-b-2 border-transparent px-0.5 pt-0.5 pb-0 data-[state=active]:bg-transparent data-[state=active]:shadow-none"
                >
                  {label}
                  {!contents.loading && (
                    <span className="text-muted-foreground font-normal tabular-nums">
                      ({counts[index]})
                    </span>
                  )}
                </TabsTrigger>
              ))}
            </TabsList>
            <div className="flex-1" />
            <div className="relative">
              <Search className="text-muted-foreground pointer-events-none absolute top-1/2 left-2.5 size-4 -translate-y-1/2" />
              <Input
                ref={searchInput}
                value={search}
                placeholder="Search"
                aria-label="Search the contents"
                className="h-8 w-55 pr-8 pl-8"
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
                className="ml-3"
                disabled={contents.loading || contents.failed}
                onClick={() => setAdding(true)}
              >
                <Plus />
                Add
              </Button>
            )}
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
        open={adding && managed}
        blocked={blocked}
        track={actions.track}
        onInstallStart={action.joinContent}
        onLostFailure={actions.reportFailure}
        onClose={() => setAdding(false)}
      />
      <ContentDetailDialog
        instance={instance}
        item={shownDetail}
        blocked={blocked}
        readOnly={!managed}
        installing={
          shownDetail !== null && updating.has(pathKey(shownDetail.path))
        }
        failure={actions.failure}
        refreshKey={contents.items}
        onInstall={(item, file) =>
          update(item, { source: file.source, fileId: file.id })
        }
        onDismissFailure={actions.dismissFailure}
        onClose={() => setDetail(null)}
      />
    </Tabs>
  );
}
