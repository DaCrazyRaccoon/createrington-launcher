import { useMemo, useRef, useState, type ReactNode } from "react";
import {
  Badge,
  Button,
  cn,
  DropdownMenuItem,
  Input,
  Skeleton,
  Tabs,
} from "@createrington/ui";
import {
  Copy,
  Play,
  RefreshCw,
  Search,
  Server,
  SquareArrowOutUpRight,
  Star,
  X,
} from "lucide-react";
import type { MainAction } from "@/hooks/use-main-action";
import type { Servers } from "@/pages/servers/hooks/use-servers";
import type { Instance } from "@/lib/instances";
import { modpackOf } from "@/lib/modpack";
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
} from "@/lib/servers";
import { menuPointOf, type MenuPoint } from "@/lib/menuPoint";
import { createShortcut } from "@/lib/shortcuts";
import { showFailure, showSaved, showShortcutMade } from "@/lib/toasts";
import { trackWidths } from "@/lib/trackWidths";
import { ContentIcon } from "@/components/content-tiles";
import { ContextMenu } from "@/components/ui/context-menu";
import { DataTableScroller } from "@/components/ui/data-table";
import { Hint } from "@/components/ui/hint";
import { StillImage } from "@/components/ui/still-image";
import {
  JoinServerDialog,
  type ServerPick,
} from "@/pages/servers/components/JoinServerDialog";
import { Motd } from "@/pages/servers/components/Motd";
import { TitledPage } from "@/components/page-frame";
import { PlayerHead } from "@/components/player-head";
import { UnderlineTab, UnderlineTabsList } from "@/components/ui/tabs";

interface ServersPageProps {
  servers: Servers;
  action: MainAction;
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

const BUSY_HINT = "The launcher is busy";
const PLAYING_HINT = "The game is running";
const LOADING_ROWS = 4;

const TABS_SLOT =
  "order-2 h-10 basis-full justify-start @min-[830px]:order-none @min-[830px]:ml-7 @min-[830px]:h-13 @min-[830px]:basis-auto";
const TOOLS_SLOT =
  "order-1 ml-7 flex h-13 flex-1 items-center gap-3 @min-[830px]:order-none @min-[830px]:ml-0 @min-[830px]:flex-none";
const ROW = "group border-border grid h-22 items-center border-b";
const ROW_PADDING = 24;
const ROW_GAP = 14;
const COLUMNS = [
  { width: 56, grow: 0 },
  { width: 230 },
  { width: 188 },
  { width: 100, grow: 0 },
];
const TRACKS = trackWidths(
  COLUMNS,
  2 * ROW_PADDING + (COLUMNS.length - 1) * ROW_GAP,
);
const ROW_STYLE = {
  gridTemplateColumns: TRACKS.widths.join(" "),
  columnGap: ROW_GAP,
  paddingInline: ROW_PADDING,
};

function ServerIcon({ row, onStar }: { row: ServerRow; onStar: () => void }) {
  const icon = iconOf(row);
  const [failed, setFailed] = useState<string | null>(null);
  return (
    <span className="relative block size-14 shrink-0">
      {icon && failed !== icon ? (
        <StillImage
          src={icon}
          alt=""
          draggable={false}
          className="size-14 rounded-md [image-rendering:pixelated]"
          onError={() => setFailed(icon)}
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
    <span className="bg-secondary text-muted-foreground inline-flex h-5 max-w-56 min-w-0 items-center gap-1.5 rounded-full pr-2 pl-1 text-[11px] font-medium">
      <ContentIcon
        sources={[modpack.icon, modpack.fallbackIcon]}
        className="size-3.5 rounded-xs"
      />
      <span className="truncate">{instance.name}</span>
    </span>
  );
}

function Details({
  row,
  instances,
}: {
  row: ServerRow;
  instances: Instance[];
}) {
  const lines = motdLines(row.status);
  const dimmed = row.status.state !== "online";
  return (
    <div className="flex min-w-0 flex-col gap-0.5">
      <div className="flex min-w-0 items-center gap-2">
        <span className="max-w-[65%] shrink-0 truncate text-[15px] leading-5 font-semibold">
          {row.name}
        </span>
        {instances.map((instance) => (
          <ModpackChip key={instance.id} instance={instance} />
        ))}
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
    <div className="flex min-w-0 items-center gap-3">
      <Badge
        variant="outline"
        className={cn(
          "w-[68px] shrink-0 justify-center",
          STATE_CLASSES[status.state],
        )}
      >
        {STATE_LABELS[status.state]}
      </Badge>
      <div className="flex h-[18px] min-w-0 items-center gap-1.5">
        {shown.length > 0 && (
          <span className="flex shrink-0 items-center -space-x-1.5">
            {shown.map((player, at) => (
              <Hint key={at} text={player.name} side="top">
                <span className="ring-card relative rounded-xs ring-2">
                  <PlayerHead
                    skinUrl={player.skinUrl}
                    className="size-[18px] rounded-xs"
                  />
                </span>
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

function JoinButton({
  reason,
  onJoin,
}: {
  reason: string | null;
  onJoin: () => void;
}) {
  const joinable = reason === null;
  return (
    <div className="flex justify-end">
      <Hint text={reason ?? ""} side="top" when={() => reason !== null}>
        <Button
          variant="outline"
          size="sm"
          aria-disabled={!joinable || undefined}
          className={cn(!joinable && "opacity-50")}
          onClick={joinable ? onJoin : undefined}
        >
          Join
        </Button>
      </Hint>
    </div>
  );
}

function LoadingRow() {
  return (
    <div className={ROW} style={ROW_STYLE}>
      <Skeleton className="size-14 rounded-md" />
      <div className="flex flex-col gap-2">
        <Skeleton className="h-4 w-40" />
        <Skeleton className="h-3 w-64" />
        <Skeleton className="h-3 w-48" />
      </div>
      <Skeleton className="h-5 w-[68px] rounded-full" />
      <div />
    </div>
  );
}

export function ServersPage({
  servers,
  action,
  notice,
  onJoin,
}: ServersPageProps) {
  const [tab, setTab] = useState<ServerFilter>("all");
  const [search, setSearch] = useState("");
  const [choosing, setChoosing] = useState<ServerRow | null>(null);
  const [purpose, setPurpose] = useState<ServerPick>("join");
  const [menu, setMenu] = useState<{
    row: ServerRow;
    at: MenuPoint;
    open: boolean;
  } | null>(null);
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

  const instancesOf = (row: ServerRow) =>
    row.instances
      .map((id) => known.get(id))
      .filter((listed): listed is Instance => listed !== undefined);
  const reason = action.playing ? PLAYING_HINT : action.busy ? BUSY_HINT : null;

  function makeShortcut(instance: string, row: ServerRow) {
    createShortcut(instance, row.name, { server: row.key })
      .then(showShortcutMade)
      .catch(showFailure);
  }

  function pickFor(row: ServerRow, wanted: ServerPick) {
    if (row.instances.length > 1) {
      setPurpose(wanted);
      setChoosing(row);
    } else if (wanted === "join") {
      onJoin(row.instances[0], row.key);
    } else {
      makeShortcut(row.instances[0], row);
    }
  }

  function copyAddress(row: ServerRow) {
    navigator.clipboard
      .writeText(row.key)
      .then(() => showSaved("Address copied", row.key))
      .catch(showFailure);
  }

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
            <UnderlineTabsList className={TABS_SLOT}>
              {TABS.map(({ id, label }, index) => (
                <UnderlineTab key={id} value={id}>
                  {label}
                  {rows !== null && (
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
                <div
                  className="@container"
                  style={{ minWidth: TRACKS.minWidth }}
                >
                  {Array.from({ length: LOADING_ROWS }, (_, index) => (
                    <LoadingRow key={index} />
                  ))}
                </div>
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
                <ul
                  className="@container"
                  style={{ minWidth: TRACKS.minWidth }}
                >
                  {shown.map((row) => (
                    <li
                      key={row.key}
                      data-row-key={row.key}
                      className={ROW}
                      style={ROW_STYLE}
                      onContextMenu={(event) =>
                        setMenu({ row, at: menuPointOf(event), open: true })
                      }
                    >
                      <ServerIcon
                        row={row}
                        onStar={() => servers.star(row.key)}
                      />
                      <Details row={row} instances={instancesOf(row)} />
                      <StatusCell row={row} />
                      <JoinButton
                        reason={reason}
                        onJoin={() => pickFor(row, "join")}
                      />
                    </li>
                  ))}
                </ul>
              )}
            </DataTableScroller>
          </div>
        </section>
      </TitledPage>
      <ContextMenu
        at={menu?.open ? menu.at : null}
        label={menu?.row.name ?? "Server"}
        onClose={() => setMenu((shown) => shown && { ...shown, open: false })}
      >
        {menu && (
          <>
            <DropdownMenuItem
              disabled={reason !== null}
              onSelect={() => pickFor(menu.row, "join")}
            >
              <Play />
              Join
            </DropdownMenuItem>
            <DropdownMenuItem onSelect={() => pickFor(menu.row, "shortcut")}>
              <SquareArrowOutUpRight />
              Create shortcut
            </DropdownMenuItem>
            <DropdownMenuItem onSelect={() => copyAddress(menu.row)}>
              <Copy />
              Copy address
            </DropdownMenuItem>
          </>
        )}
      </ContextMenu>
      <JoinServerDialog
        server={choosing}
        purpose={purpose}
        instances={servers.instances}
        onPick={(picked, server) => {
          const row = choosing;
          setChoosing(null);
          if (purpose === "join") onJoin(picked, server);
          else if (row) makeShortcut(picked, row);
        }}
        onClose={() => setChoosing(null)}
      />
    </Tabs>
  );
}
