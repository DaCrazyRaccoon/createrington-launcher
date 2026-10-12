import { useMemo, useRef, useState, type ReactNode } from "react";
import {
  Badge,
  Button,
  cn,
  Input,
  Skeleton,
  Tabs,
  TabsList,
  TabsTrigger,
} from "@createrington/ui";
import { Plus, Search, Server, Star, Trash2, X } from "lucide-react";
import type { MainAction } from "../hooks/use-main-action";
import type { Servers } from "../hooks/use-servers";
import { isCutOff } from "../lib/cutOff";
import type { Instance } from "../lib/instances";
import { modpackOf } from "../lib/modpack";
import {
  iconOf,
  inFilter,
  playersLine,
  serverMatches,
  SHOWN_HEADS,
  starredFirst,
  type ServerFilter,
  type ServerRow,
  type ServerState,
} from "../lib/servers";
import { AddServerDialog } from "./AddServerDialog";
import { ContentIcon } from "./content-tiles";
import {
  DataTable,
  DataTableScroller,
  type DataTableColumn,
} from "./data-table";
import { Hint } from "./Hint";
import { JoinServerDialog } from "./JoinServerDialog";
import { TitledPage } from "./page-frame";
import { PlayerHead } from "./PlayerHead";

interface ServersPageProps {
  servers: Servers;
  action: MainAction;
  instance: Instance;
  notice: ReactNode;
  onJoin: (instance: string, server: string) => void;
}

const TABS: { id: ServerFilter; label: string }[] = [
  { id: "all", label: "All" },
  { id: "starred", label: "Starred" },
  { id: "online", label: "Online" },
  { id: "offline", label: "Offline" },
];

const STATE_LABELS: Record<ServerState, string> = {
  online: "Online",
  offline: "Offline",
  unknown: "Checking",
};

const STATE_CLASSES: Record<ServerState, string> = {
  online: "border-success/30 bg-success/10 text-success",
  offline: "border-input text-muted-foreground bg-white/6",
  unknown: "border-input text-muted-foreground bg-white/6",
};

const JOIN_LABELS: Record<MainAction["action"], string> = {
  install: "Install and join",
  update: "Update and join",
  play: "Join",
};

const ADDED_HERE = "Added in the launcher";
const OFFLINE_HINT = "The server is offline";
const BUSY_HINT = "The launcher is busy";
const PLAYING_HINT = "The game is running";

const EDGE_PADDING = 24;
const ROW_HEIGHT = 64;
const LOADING_ROWS = 4;

const TABS_SLOT =
  "order-2 h-10 basis-full justify-start gap-5 rounded-none bg-transparent p-0 @min-[830px]:order-none @min-[830px]:ml-7 @min-[830px]:h-13 @min-[830px]:basis-auto";
const TOOLS_SLOT =
  "order-1 ml-7 flex h-13 flex-1 items-center gap-3 @min-[830px]:order-none @min-[830px]:ml-0 @min-[830px]:flex-none";
const HEAD_CELL =
  "sticky top-0 z-10 bg-[color-mix(in_oklab,var(--muted)_50%,var(--card))] shadow-[inset_0_-1px_0_var(--border)]";

function ServerIcon({ row, onStar }: { row: ServerRow; onStar: () => void }) {
  const icon = iconOf(row);
  return (
    <span className="relative block size-10 shrink-0">
      {icon ? (
        <img
          src={icon}
          alt=""
          draggable={false}
          className="size-10 rounded [image-rendering:pixelated]"
        />
      ) : (
        <span className="bg-muted text-muted-foreground flex size-10 items-center justify-center rounded">
          <Server className="size-5" />
        </span>
      )}
      {row.starred && (
        <span
          aria-hidden="true"
          className="bg-card text-primary absolute -right-1.5 -bottom-1.5 grid size-[18px] place-items-center rounded-full transition-opacity group-hover:opacity-0"
        >
          <Star className="size-3 fill-current" />
        </span>
      )}
      <button
        type="button"
        aria-pressed={row.starred}
        aria-label={row.starred ? `Unstar ${row.name}` : `Star ${row.name}`}
        className={cn(
          "absolute inset-0 grid place-items-center rounded opacity-0 transition-opacity group-hover:opacity-100 focus-visible:opacity-100 focus-visible:outline-none",
          row.starred ? "text-primary" : "text-foreground",
        )}
        onClick={(event) => {
          event.stopPropagation();
          onStar();
        }}
      >
        <Star
          className={cn(
            "size-5 drop-shadow-[0_1px_3px_rgb(0_0_0/0.9)]",
            row.starred && "fill-current",
          )}
        />
      </button>
    </span>
  );
}

function ModpackCell({ instances }: { instances: Instance[] }) {
  const names = useRef<HTMLSpanElement>(null);
  if (instances.length === 0) return null;
  const label = instances.map((instance) => instance.name).join(", ");
  return (
    <Hint text={label} side="top" when={() => isCutOff(names.current)}>
      <div className="flex items-center gap-2">
        <span className="flex shrink-0 items-center -space-x-1.5">
          {instances.map((instance) => {
            const modpack = modpackOf(instance);
            return (
              <ContentIcon
                key={instance.id}
                sources={[modpack.icon, modpack.fallbackIcon]}
                className="ring-card size-6 rounded-sm ring-2"
              />
            );
          })}
        </span>
        <span ref={names} className="truncate">
          {label}
        </span>
      </div>
    </Hint>
  );
}

function NameCell({ row, onStar }: { row: ServerRow; onStar: () => void }) {
  return (
    <div className="flex items-center gap-3">
      <ServerIcon row={row} onStar={onStar} />
      <span className="flex min-w-0 flex-col justify-center">
        <span className="truncate leading-[18px] font-medium">{row.name}</span>
        <span className="text-muted-foreground truncate text-xs leading-4">
          {row.address}
          {row.origin === "launcher" && ` · ${ADDED_HERE}`}
        </span>
      </span>
    </div>
  );
}

function PlayersCell({ row }: { row: ServerRow }) {
  const { status } = row;
  const shown =
    status.state === "online" ? status.players.slice(0, SHOWN_HEADS) : [];
  const hidden = status.state === "online" ? status.online - shown.length : 0;
  const line = playersLine(status);
  return (
    <div className="flex items-center gap-2">
      {shown.length > 0 && (
        <span className="flex shrink-0 items-center gap-[3px]">
          {shown.map((player) => (
            <Hint key={player.uuid} text={player.name} side="top">
              <PlayerHead
                skinUrl={player.skinUrl}
                className="size-5 rounded-xs"
              />
            </Hint>
          ))}
          {hidden > 0 && (
            <span className="bg-secondary text-muted-foreground inline-flex h-5 items-center rounded-xs px-1 text-[11px] font-medium tabular-nums">
              +{hidden}
            </span>
          )}
        </span>
      )}
      <span className="text-muted-foreground truncate tabular-nums">
        {line}
      </span>
    </div>
  );
}

interface JoinCellProps {
  row: ServerRow;
  label: string;
  reason: string | null;
  onJoin: () => void;
  onRemove?: () => void;
}

function JoinCell({ row, label, reason, onJoin, onRemove }: JoinCellProps) {
  const joinable = reason === null;
  return (
    <div className="flex items-center justify-end gap-2">
      <Hint text={reason ?? ""} side="top" when={() => reason !== null}>
        <Button
          variant="outline"
          size="sm"
          aria-disabled={!joinable || undefined}
          className={cn(!joinable && "opacity-50")}
          onClick={joinable ? onJoin : undefined}
        >
          {label}
        </Button>
      </Hint>
      {onRemove && (
        <Hint text="Remove from the launcher" side="top">
          <Button
            variant="outline"
            size="sm"
            aria-label={`Remove ${row.name} from the launcher`}
            onClick={onRemove}
          >
            <Trash2 />
          </Button>
        </Hint>
      )}
    </div>
  );
}

function rowClass() {
  return "group";
}

export function ServersPage({
  servers,
  action,
  instance,
  notice,
  onJoin,
}: ServersPageProps) {
  const [tab, setTab] = useState<ServerFilter>("all");
  const [search, setSearch] = useState("");
  const [adding, setAdding] = useState(false);
  const [choosing, setChoosing] = useState<ServerRow | null>(null);
  const scroller = useRef<HTMLDivElement>(null);
  const searchInput = useRef<HTMLInputElement>(null);
  const rows = servers.rows;
  const loading = rows === null && !servers.failed;
  const known = useMemo(
    () => new Map(servers.instances.map((listed) => [listed.id, listed])),
    [servers.instances],
  );

  const counts = TABS.map(
    ({ id }) => rows?.filter((row) => inFilter(row, id)).length ?? 0,
  );
  const shown = starredFirst(
    (rows ?? []).filter(
      (row) => inFilter(row, tab) && serverMatches(row, search),
    ),
  );

  const columns = useMemo<DataTableColumn<ServerRow>[]>(() => {
    const instancesOf = (row: ServerRow) =>
      row.instances
        .map((id) => known.get(id))
        .filter((listed): listed is Instance => listed !== undefined);
    const reasonFor = (row: ServerRow) =>
      action.playing
        ? PLAYING_HINT
        : action.busy
          ? BUSY_HINT
          : row.status.state === "offline"
            ? OFFLINE_HINT
            : null;
    return [
      {
        key: "server",
        header: "Server",
        width: 240,
        grow: 1,
        render: (row) => (
          <NameCell row={row} onStar={() => servers.star(row.key)} />
        ),
        skeleton: () => (
          <div className="flex items-center gap-3">
            <Skeleton className="size-10 rounded" />
            <div className="flex flex-col gap-1.5">
              <Skeleton className="h-3.5 w-36" />
              <Skeleton className="h-3 w-48" />
            </div>
          </div>
        ),
      },
      {
        key: "modpack",
        header: "Modpack",
        width: 180,
        render: (row) => <ModpackCell instances={instancesOf(row)} />,
        skeleton: () => (
          <div className="flex items-center gap-2">
            <Skeleton className="size-6 rounded-sm" />
            <Skeleton className="h-3.5 w-28" />
          </div>
        ),
      },
      {
        key: "status",
        header: "Status",
        width: 120,
        render: (row) => (
          <Badge
            variant="outline"
            className={cn("shrink-0", STATE_CLASSES[row.status.state])}
          >
            {STATE_LABELS[row.status.state]}
          </Badge>
        ),
        skeleton: () => <Skeleton className="h-5 w-16 rounded-full" />,
      },
      {
        key: "players",
        header: "Players",
        width: 210,
        render: (row) => <PlayersCell row={row} />,
        skeleton: () => <Skeleton className="h-3.5 w-24" />,
      },
      {
        key: "join",
        width: 220,
        align: "right",
        render: (row) => {
          const own =
            row.instances.length === 1 && row.instances[0] === instance.id;
          return (
            <JoinCell
              row={row}
              label={own ? JOIN_LABELS[action.action] : "Join"}
              reason={reasonFor(row)}
              onJoin={() =>
                row.instances.length > 1
                  ? setChoosing(row)
                  : onJoin(row.instances[0], row.key)
              }
              onRemove={
                row.origin === "launcher"
                  ? () => servers.remove(row.key)
                  : undefined
              }
            />
          );
        },
        skeleton: () => null,
      },
    ];
  }, [action, instance.id, known, onJoin, servers]);

  function changeTab(next: string) {
    setTab(next as ServerFilter);
    scroller.current?.scrollTo({ top: 0 });
  }

  function changeSearch(next: string) {
    setSearch(next);
    scroller.current?.scrollTo({ top: 0 });
  }

  return (
    <Tabs value={tab} className="contents" onValueChange={changeTab}>
      <TitledPage
        wraps
        header={
          <>
            <h1 className="text-base font-semibold">Servers</h1>
            <TabsList className={TABS_SLOT}>
              {TABS.map(({ id, label }, index) => (
                <TabsTrigger
                  key={id}
                  value={id}
                  className="hover:text-foreground data-[state=active]:border-primary h-full gap-1.5 rounded-none border-b-2 border-transparent px-0.5 pt-0.5 pb-0 data-[state=active]:bg-transparent data-[state=active]:shadow-none"
                >
                  {label}
                  {rows !== null && (
                    <span className="text-muted-foreground font-normal tabular-nums">
                      ({counts[index]})
                    </span>
                  )}
                </TabsTrigger>
              ))}
            </TabsList>
            <div className="hidden flex-1 @min-[830px]:block" />
            <div className={TOOLS_SLOT}>
              <div className="relative flex-1">
                <Search className="text-muted-foreground pointer-events-none absolute top-1/2 left-2.5 size-4 -translate-y-1/2" />
                <Input
                  ref={searchInput}
                  value={search}
                  placeholder="Search"
                  aria-label="Search the servers"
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
              <Button
                variant="outline"
                size="sm"
                disabled={rows === null}
                onClick={() => setAdding(true)}
              >
                <Plus />
                Add
              </Button>
            </div>
          </>
        }
        notice={notice}
      >
        <section aria-label="Servers" className="relative flex min-h-0 flex-1">
          <div className="bg-card border-border flex min-w-0 flex-1 flex-col overflow-hidden border-t">
            <DataTableScroller ref={scroller}>
              {servers.failed ? (
                <div className="text-destructive flex flex-col items-center gap-3 px-4 py-8 text-center">
                  <p>The servers could not be read.</p>
                  <Button
                    variant="outline"
                    size="sm"
                    className="mb-1"
                    onClick={servers.retry}
                  >
                    Try again
                  </Button>
                </div>
              ) : rows !== null && rows.length === 0 ? (
                <div className="text-muted-foreground flex flex-col items-center gap-1 px-4 py-8 text-center">
                  <p className="text-foreground font-medium">No servers yet</p>
                  <p>
                    A server you add in the game shows up here the next time you
                    open this page.
                  </p>
                </div>
              ) : rows !== null && shown.length === 0 ? (
                <p className="text-muted-foreground px-4 py-8 text-center">
                  Nothing matches.
                </p>
              ) : (
                <DataTable
                  columns={columns}
                  rows={shown}
                  rowKey={(row) => row.key}
                  rowClassName={rowClass}
                  rowHeight={ROW_HEIGHT}
                  edgePadding={EDGE_PADDING}
                  headerClassName="[&_tr]:border-b-0"
                  headCellClassName={HEAD_CELL}
                  loading={loading}
                  loadingRows={LOADING_ROWS}
                />
              )}
            </DataTableScroller>
          </div>
        </section>
      </TitledPage>
      <AddServerDialog
        open={adding}
        instance={instance}
        instances={servers.instances}
        onAdd={servers.add}
        onClose={() => setAdding(false)}
      />
      <JoinServerDialog
        server={choosing}
        instances={servers.instances}
        onPick={(picked, server) => {
          setChoosing(null);
          onJoin(picked, server);
        }}
        onClose={() => setChoosing(null)}
      />
    </Tabs>
  );
}
