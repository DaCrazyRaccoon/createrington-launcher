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
import {
  Eye,
  EyeOff,
  Plus,
  RefreshCw,
  Search,
  Server,
  Star,
  Trash2,
  X,
} from "lucide-react";
import type { MainAction } from "../hooks/use-main-action";
import type { Servers } from "../hooks/use-servers";
import type { Instance } from "../lib/instances";
import { modpackOf } from "../lib/modpack";
import {
  iconOf,
  inFilter,
  MOTD_LINES,
  motdLines,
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
import { DataTableScroller } from "./data-table";
import { Hint } from "./Hint";
import { JoinServerDialog } from "./JoinServerDialog";
import { Motd } from "./Motd";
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

const HIDDEN_TAB: { id: ServerFilter; label: string } = {
  id: "hidden",
  label: "Hidden",
};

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
const LOADING_ROWS = 4;

const TABS_SLOT =
  "order-2 h-10 basis-full justify-start gap-5 rounded-none bg-transparent p-0 @min-[830px]:order-none @min-[830px]:ml-7 @min-[830px]:h-13 @min-[830px]:basis-auto";
const TOOLS_SLOT =
  "order-1 ml-7 flex h-13 flex-1 items-center gap-3 @min-[830px]:order-none @min-[830px]:ml-0 @min-[830px]:flex-none";
const ROW =
  "group border-border grid h-22 grid-cols-[56px_minmax(0,1fr)_150px_200px] items-center gap-3.5 border-b px-6";

function ServerIcon({ row, onStar }: { row: ServerRow; onStar: () => void }) {
  const icon = iconOf(row);
  return (
    <span className="relative block size-14 shrink-0">
      {icon ? (
        <img
          src={icon}
          alt=""
          draggable={false}
          className="size-14 rounded-md [image-rendering:pixelated]"
        />
      ) : (
        <span className="bg-muted text-muted-foreground flex size-14 items-center justify-center rounded-md">
          <Server className="size-6" />
        </span>
      )}
      {row.starred && (
        <span
          aria-hidden="true"
          className="bg-card text-primary absolute -right-1.5 -bottom-1.5 grid size-5 place-items-center rounded-full transition-opacity group-hover:opacity-0"
        >
          <Star className="size-[13px] fill-current" />
        </span>
      )}
      <button
        type="button"
        aria-pressed={row.starred}
        aria-label={row.starred ? `Unstar ${row.name}` : `Star ${row.name}`}
        className={cn(
          "absolute inset-0 grid place-items-center rounded-md opacity-0 transition-opacity group-hover:opacity-100 focus-visible:opacity-100 focus-visible:outline-none",
          row.starred ? "text-primary" : "text-foreground",
        )}
        onClick={onStar}
      >
        <Star
          className={cn(
            "size-6 drop-shadow-[0_1px_3px_rgb(0_0_0/0.9)]",
            row.starred && "fill-current",
          )}
        />
      </button>
    </span>
  );
}

function ModpackChip({ instance }: { instance: Instance }) {
  const modpack = modpackOf(instance);
  return (
    <span className="bg-secondary text-muted-foreground inline-flex h-5 max-w-56 shrink-0 items-center gap-1.5 rounded-full pr-2 pl-1 text-[11px] font-medium">
      <ContentIcon
        sources={[modpack.icon, modpack.fallbackIcon]}
        className="size-3.5 rounded-xs"
      />
      <span className="truncate">{instance.name}</span>
    </span>
  );
}

interface DetailsProps {
  row: ServerRow;
  instances: Instance[];
}

function Details({ row, instances }: DetailsProps) {
  const lines = motdLines(row.status);
  const dimmed = row.status.state !== "online";
  return (
    <div className="flex min-w-0 flex-col gap-0.5">
      <div className="flex min-w-0 items-center gap-2">
        <span className="truncate text-[15px] leading-5 font-semibold">
          {row.name}
        </span>
        {instances.map((instance) => (
          <ModpackChip key={instance.id} instance={instance} />
        ))}
        {row.origin === "launcher" && (
          <span className="text-muted-foreground shrink-0 text-[11px]">
            {ADDED_HERE}
          </span>
        )}
      </div>
      {lines.length > 0 ? (
        <Motd
          lines={lines}
          rows={MOTD_LINES}
          className={cn("text-[13px] leading-[18px]", dimmed && "opacity-50")}
        />
      ) : (
        <div className="text-muted-foreground flex h-9 flex-col text-[13px] leading-[18px]">
          <span className="truncate">{row.address}</span>
        </div>
      )}
    </div>
  );
}

function StatusCell({ row }: { row: ServerRow }) {
  const { status } = row;
  const shown =
    status.state === "online" ? status.players.slice(0, SHOWN_HEADS) : [];
  const line = playersLine(status);
  return (
    <div className="flex min-w-0 flex-col items-start gap-1.5">
      <Badge
        variant="outline"
        className={cn("shrink-0", STATE_CLASSES[status.state])}
      >
        {STATE_LABELS[status.state]}
      </Badge>
      <div className="flex h-[18px] min-w-0 items-center gap-1.5">
        {shown.length > 0 && (
          <span className="flex shrink-0 items-center gap-[3px]">
            {shown.map((player) => (
              <Hint key={player.uuid} text={player.name} side="top">
                <PlayerHead
                  skinUrl={player.skinUrl}
                  className="size-[18px] rounded-xs"
                />
              </Hint>
            ))}
          </span>
        )}
        <span className="text-muted-foreground truncate text-xs tabular-nums">
          {line}
        </span>
      </div>
    </div>
  );
}

interface ActionsProps {
  row: ServerRow;
  label: string;
  reason: string | null;
  onJoin: () => void;
  onRemove?: () => void;
  onHide?: () => void;
  onShow?: () => void;
}

function Actions({
  row,
  label,
  reason,
  onJoin,
  onRemove,
  onHide,
  onShow,
}: ActionsProps) {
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
      {onHide && (
        <Hint text="Hide" side="top">
          <Button
            variant="outline"
            size="sm"
            aria-label={`Hide ${row.name}`}
            onClick={onHide}
          >
            <EyeOff />
          </Button>
        </Hint>
      )}
      {onShow && (
        <Hint text="Show again" side="top">
          <Button
            variant="outline"
            size="sm"
            aria-label={`Show ${row.name} again`}
            onClick={onShow}
          >
            <Eye />
          </Button>
        </Hint>
      )}
    </div>
  );
}

function LoadingRow() {
  return (
    <div className={ROW}>
      <Skeleton className="size-14 rounded-md" />
      <div className="flex flex-col gap-2">
        <Skeleton className="h-4 w-40" />
        <Skeleton className="h-3 w-64" />
        <Skeleton className="h-3 w-48" />
      </div>
      <Skeleton className="h-5 w-16 rounded-full" />
      <div />
    </div>
  );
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

  const hiddenCount = rows?.filter((row) => row.hidden).length ?? 0;
  const tabs =
    hiddenCount > 0 || tab === "hidden" ? [...TABS, HIDDEN_TAB] : TABS;
  const counts = tabs.map(
    ({ id }) => rows?.filter((row) => inFilter(row, id)).length ?? 0,
  );
  const shown = starredFirst(
    (rows ?? []).filter(
      (row) => inFilter(row, tab) && serverMatches(row, search),
    ),
  );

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
              {tabs.map(({ id, label }, index) => (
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
              <Hint text="Refresh" side="bottom">
                <Button
                  variant="outline"
                  size="sm"
                  aria-label="Refresh the servers"
                  aria-disabled={servers.refreshing || undefined}
                  onClick={servers.refresh}
                >
                  <RefreshCw
                    className={cn(servers.refreshing && "animate-spin")}
                  />
                </Button>
              </Hint>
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
              ) : loading ? (
                Array.from({ length: LOADING_ROWS }, (_, index) => (
                  <LoadingRow key={index} />
                ))
              ) : rows !== null && rows.length === 0 ? (
                <div className="text-muted-foreground flex flex-col items-center gap-1 px-4 py-8 text-center">
                  <p className="text-foreground font-medium">No servers yet</p>
                  <p>
                    A server you add in the game shows up here the next time you
                    open this page.
                  </p>
                </div>
              ) : shown.length === 0 ? (
                <p className="text-muted-foreground px-4 py-8 text-center">
                  Nothing matches.
                </p>
              ) : (
                <ul>
                  {shown.map((row) => {
                    const own =
                      row.instances.length === 1 &&
                      row.instances[0] === instance.id;
                    return (
                      <li key={row.key} data-row-key={row.key} className={ROW}>
                        <ServerIcon
                          row={row}
                          onStar={() => servers.star(row.key)}
                        />
                        <Details row={row} instances={instancesOf(row)} />
                        <StatusCell row={row} />
                        <Actions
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
                          onHide={
                            row.origin === "game" && !row.hidden
                              ? () => servers.hide(row.key, true)
                              : undefined
                          }
                          onShow={
                            row.hidden
                              ? () => servers.hide(row.key, false)
                              : undefined
                          }
                        />
                      </li>
                    );
                  })}
                </ul>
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
