import {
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
  Input,
  Tabs,
  TabsList,
  TabsTrigger,
} from "@createrington/ui";
import { ExternalLink, Package, Search } from "lucide-react";
import type { Contents } from "../hooks/use-contents";
import { matches, type ContentFolder, type ContentItem } from "../lib/contents";
import { openLink } from "../lib/links";
import {
  DataTable,
  type DataTableAction,
  type DataTableColumn,
} from "./data-table";
import { TitledPage } from "./page-frame";

interface ContentsPageProps {
  contents: Contents;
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
const OVERSCAN_ROWS = 12;
const KEEP_ROWS = 4;

const HEAD_CELL =
  "sticky top-0 z-10 bg-[color-mix(in_oklab,var(--muted)_50%,var(--card))] shadow-[inset_0_-1px_0_var(--border)]";

function ContentIcon({ item }: { item: ContentItem }) {
  const sources = [item.iconUrl, item.logoUrl].filter(
    (source): source is string => source !== null,
  );
  const [failed, setFailed] = useState(0);
  const src = sources[failed];
  if (!src) {
    return (
      <span className="bg-muted text-muted-foreground flex size-7 shrink-0 items-center justify-center rounded-md">
        <Package className="size-4" />
      </span>
    );
  }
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

function OriginCell({ item }: { item: ContentItem }) {
  switch (item.origin.origin) {
    case "pack":
      return <span className="text-muted-foreground">Modpack</span>;
    case "added":
      return (
        <Badge
          variant="outline"
          className="border-primary/30 bg-primary/15 text-primary"
        >
          Added
        </Badge>
      );
    case "by-hand":
      return <Badge variant="outline">Added manually</Badge>;
  }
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
      setRange((previous) => {
        const { start, end } = previous;
        const keptAbove = start > 0 ? KEEP_ROWS : 0;
        const keptBelow = end < count ? KEEP_ROWS : 0;
        const inside =
          first >= start + keptAbove && last <= end - keptBelow && end <= count;
        if (inside) return previous;
        return {
          start: Math.max(0, first - OVERSCAN_ROWS),
          end: Math.min(count, last + OVERSCAN_ROWS),
        };
      });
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

function rowActions(item: ContentItem): DataTableAction[] {
  const page = item.pageUrl;
  if (!page) return [];
  return [
    {
      label: "Open page",
      icon: ExternalLink,
      hint: false,
      onClick: () => {
        openLink(page).catch(() => undefined);
      },
    },
  ];
}

function rowClass(item: ContentItem): string | undefined {
  return item.enabled ? undefined : "opacity-60";
}

function rowKeyOf(item: ContentItem): string {
  return item.path;
}

export function ContentsPage({ contents, notice }: ContentsPageProps) {
  const [tab, setTab] = useState<Kind>("all");
  const [search, setSearch] = useState("");
  const scroller = useRef<HTMLDivElement>(null);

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

  const columns = useMemo<DataTableColumn<ContentItem>[]>(
    () => [
      {
        key: "name",
        header: "Name",
        minWidth: 240,
        render: (item) => (
          <div className="flex min-w-0 items-center gap-3">
            <ContentIcon key={item.iconUrl ?? item.logoUrl ?? ""} item={item} />
            <div className="flex min-w-0 flex-col">
              <div className="flex min-w-0 items-center gap-1.5">
                <span className="min-w-0 truncate font-medium">
                  {item.title}
                </span>
                {!item.enabled && (
                  <Badge
                    variant="outline"
                    className="text-muted-foreground h-4.5 py-0"
                  >
                    Disabled
                  </Badge>
                )}
              </div>
              <span className="text-muted-foreground truncate text-xs">
                {item.name}
              </span>
            </div>
          </div>
        ),
      },
      {
        key: "author",
        header: "Author",
        width: 150,
        cellClassName: "text-muted-foreground",
        render: (item) =>
          item.author && <span className="block truncate">{item.author}</span>,
      },
      {
        key: "origin",
        header: "Origin",
        width: 150,
        render: (item) => <OriginCell item={item} />,
      },
    ],
    [],
  );

  function changeTab(next: string) {
    setTab(next as Kind);
    scroller.current?.scrollTo({ top: 0 });
  }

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
                type="search"
                value={search}
                placeholder="Search"
                aria-label="Search the contents"
                className="h-8 w-55 pl-8"
                onChange={(event) => {
                  setSearch(event.target.value);
                  scroller.current?.scrollTo({ top: 0 });
                }}
              />
            </div>
          </>
        }
        notice={notice}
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
                  actions={rowActions}
                  actionSlots={1}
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
    </Tabs>
  );
}
