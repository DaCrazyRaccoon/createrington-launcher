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
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
  Input,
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
  Package,
  Search,
  Trash2,
  X,
} from "lucide-react";
import type { ContentActions } from "../hooks/use-content-actions";
import type { ContentUpdatesByPath } from "../hooks/use-content-updates";
import type { Contents } from "../hooks/use-contents";
import type { MainAction } from "../hooks/use-main-action";
import {
  displayName,
  isCustom,
  matches,
  siteOf,
  updateLabel,
  type ContentFolder,
  type ContentItem,
  type ContentSite,
  type ContentUpdate,
} from "../lib/contents";
import { openLink } from "../lib/links";
import { DataTable, type DataTableColumn } from "./data-table";
import { DeleteContentDialog } from "./DeleteContentDialog";
import { Hint } from "./Hint";
import { Notice } from "./Notice";
import { TitledPage } from "./page-frame";

interface ContentsPageProps {
  contents: Contents;
  updates: ContentUpdatesByPath;
  actions: ContentActions;
  action: Pick<MainAction, "busy" | "playing">;
  notice: ReactNode;
}

type Kind = "all" | ContentFolder;

const TABS: { id: Kind; label: string }[] = [
  { id: "all", label: "All" },
  { id: "mods", label: "Mods" },
  { id: "resourcepacks", label: "Resource packs" },
  { id: "shaderpacks", label: "Shaders" },
];

const SITES: Record<ContentSite, { label: string; className: string }> = {
  curseforge: {
    label: "CurseForge",
    className: "border-[#f16436]/40 bg-[#f16436]/15 text-[#f16436]",
  },
  modrinth: {
    label: "Modrinth",
    className: "border-[#1bd96a]/35 bg-[#1bd96a]/12 text-[#1bd96a]",
  },
};

const BLOCKED_PLAYING = "Not while the game is running";
const BLOCKED_BUSY = "Wait until the modpack is ready";
const BLOCKED_WORKING = "Wait until the change is done";

const EDGE_PADDING = 24;
const LOADING_ROWS = 8;
const ROW_HEIGHT = 53;
const HEADER_HEIGHT = 40;
const OVERSCAN_ROWS = 8;
const CONTROLS_WIDTH = 112;

const HEAD_CELL =
  "sticky top-0 z-10 bg-[color-mix(in_oklab,var(--muted)_50%,var(--card))] shadow-[inset_0_-1px_0_var(--border)]";

function blockedReason(
  action: Pick<MainAction, "busy" | "playing">,
  working: boolean,
): string | null {
  if (action.playing) return BLOCKED_PLAYING;
  if (action.busy) return BLOCKED_BUSY;
  if (working) return BLOCKED_WORKING;
  return null;
}

function PackageTile() {
  return (
    <span className="bg-muted text-muted-foreground flex size-7 shrink-0 items-center justify-center rounded-md">
      <Package className="size-4" />
    </span>
  );
}

function ContentIcon({ item }: { item: ContentItem }) {
  const sources = [item.iconUrl, item.logoUrl].filter(
    (source): source is string => source !== null,
  );
  const [failed, setFailed] = useState(0);
  const src = sources[failed];
  if (!src) return <PackageTile />;
  return (
    <img
      src={src}
      alt=""
      draggable={false}
      className="size-7 shrink-0 rounded-md object-cover"
      onError={() => setFailed(failed + 1)}
    />
  );
}

function SitePill({ site }: { site: ContentSite }) {
  return (
    <span
      className={`shrink-0 rounded-full border px-1.5 text-[10px] leading-4 font-medium ${SITES[site].className}`}
    >
      {SITES[site].label}
    </span>
  );
}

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
      <ContentIcon key={item.iconUrl ?? item.logoUrl ?? ""} item={item} />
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
}: {
  item: ContentItem;
  update: ContentUpdate | undefined;
}) {
  if (!item.version && !update) return null;
  return (
    <div className="flex min-w-0 items-center gap-2">
      <span
        className={
          item.version ? "min-w-0 truncate" : "text-muted-foreground shrink-0"
        }
      >
        {item.version ?? "-"}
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
  blocked: string | null;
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

  const controls = (
    <span className="inline-flex items-center gap-1">
      <Switch
        checked={enabled}
        disabled={blocked !== null}
        aria-label={`${label} enabled`}
        onCheckedChange={(on) => onSwitch(item, on)}
      />
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label={`Actions for ${label}`}
            disabled={blocked !== null || !hasMenu}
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
              Open on {SITES[link.site].label}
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

  if (!blocked) return controls;
  return (
    <Hint text={blocked} side="top">
      <span className="inline-flex">{controls}</span>
    </Hint>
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

function rowKeyOf(item: ContentItem): string {
  return item.path;
}

export function ContentsPage({
  contents,
  updates,
  actions,
  action,
  notice,
}: ContentsPageProps) {
  const [tab, setTab] = useState<Kind>("all");
  const [search, setSearch] = useState("");
  const scroller = useRef<HTMLDivElement>(null);
  const searchInput = useRef<HTMLInputElement>(null);
  const blocked = blockedReason(action, actions.working);
  const { switched, switchOn, update, askDelete } = actions;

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

  const columns = useMemo<DataTableColumn<ContentItem>[]>(
    () => [
      {
        key: "name",
        header: "Name",
        minWidth: 240,
        render: (item) => <NameCell item={item} />,
      },
      {
        key: "version",
        header: "Version",
        width: 180,
        render: (item) => (
          <VersionCell item={item} update={updates.get(item.path)} />
        ),
      },
      {
        key: "origin",
        header: "Origin",
        width: 120,
        render: (item) => <OriginCell item={item} />,
      },
      {
        key: "controls",
        header: <span className="sr-only">Actions</span>,
        width: CONTROLS_WIDTH,
        align: "right",
        cellClassName: "overflow-visible",
        render: (item) => (
          <RowControls
            item={item}
            enabled={switched.get(item.path) ?? item.enabled}
            update={updates.get(item.path)}
            blocked={blocked}
            onSwitch={switchOn}
            onUpdate={update}
            onDelete={askDelete}
          />
        ),
      },
    ],
    [updates, switched, blocked, switchOn, update, askDelete],
  );

  const rowClass = useCallback(
    (item: ContentItem) =>
      (switched.get(item.path) ?? item.enabled) ? undefined : "opacity-60",
    [switched],
  );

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
            <div ref={scroller} className="min-h-0 flex-1 overflow-auto">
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
            </div>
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
    </Tabs>
  );
}
