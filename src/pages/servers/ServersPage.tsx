import { useMemo, useRef, useState, type ReactNode } from "react";
import { Button, cn, DropdownMenuItem, Tabs } from "@createrington/ui";
import { Copy, Play, RefreshCw, SquareArrowOutUpRight } from "lucide-react";
import type { MainAction } from "@/hooks/use-main-action";
import type { Servers } from "@/pages/servers/hooks/use-servers";
import type { Instance } from "@/lib/instances";
import {
  isInFilter,
  serverMatches,
  starredFirst,
  type ServerFilter,
  type ServerRow,
} from "@/lib/servers";
import { menuPointOf, type MenuPoint } from "@/lib/menuPoint";
import { createShortcut } from "@/lib/shortcuts";
import { showFailure, showSaved, showShortcutMade } from "@/lib/toasts";
import { ContextMenu } from "@/components/ui/context-menu";
import { DataTableScroller } from "@/components/ui/data-table";
import { EmptyState, ErrorState } from "@/components/ui/empty-state";
import { Hint } from "@/components/ui/hint";
import { PagePanel } from "@/components/ui/page-panel";
import { SearchField } from "@/components/ui/search-field";
import { Count } from "@/components/ui/count";
import {
  JoinServerDialog,
  type ServerPick,
} from "@/pages/servers/components/JoinServerDialog";
import {
  LoadingServerList,
  ServerList,
} from "@/pages/servers/components/ServerList";
import { TitledPage } from "@/components/page-frame";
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

const BUSY_HINT = "The launcher is busy";
const PLAYING_HINT = "The game is running";

const TABS_SLOT =
  "order-2 h-10 basis-full justify-start @min-[830px]:order-none @min-[830px]:ml-7 @min-[830px]:h-13 @min-[830px]:basis-auto";
const TOOLS_SLOT =
  "order-1 ml-7 flex h-13 flex-1 items-center gap-3 @min-[830px]:order-none @min-[830px]:ml-0 @min-[830px]:flex-none";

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
  const rows = servers.rows;
  const loading = rows === null && !servers.failed;
  const known = useMemo(
    () => new Map(servers.instances.map((listed) => [listed.id, listed])),
    [servers.instances],
  );

  const counts = TABS.map(
    ({ id }) => rows?.filter((row) => isInFilter(row, id)).length ?? 0,
  );
  const shown = starredFirst(
    (rows ?? []).filter(
      (row) => isInFilter(row, tab) && serverMatches(row, search),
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
                  {rows !== null && <Count>{counts[index]}</Count>}
                </UnderlineTab>
              ))}
            </UnderlineTabsList>
            <div className="hidden flex-1 @min-[830px]:block" />
            <div className={TOOLS_SLOT}>
              <SearchField
                value={search}
                label="Search the servers"
                className="flex-1"
                inputClassName="@min-[830px]:w-55"
                onChange={changeSearch}
              />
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
        <PagePanel label="Servers">
          <DataTableScroller ref={scroller}>
            {servers.failed ? (
              <ErrorState onRetry={servers.retry}>
                The servers could not be read.
              </ErrorState>
            ) : loading ? (
              <LoadingServerList />
            ) : rows !== null && rows.length === 0 ? (
              <EmptyState title="No servers yet">
                A server you add in the game shows up here the next time you
                open this page.
              </EmptyState>
            ) : shown.length === 0 ? (
              <EmptyState>Nothing matches.</EmptyState>
            ) : (
              <ServerList
                rows={shown}
                reason={reason}
                instancesOf={instancesOf}
                onStar={(row) => servers.star(row.key)}
                onJoin={(row) => pickFor(row, "join")}
                onMenu={(row, event) =>
                  setMenu({ row, at: menuPointOf(event), open: true })
                }
              />
            )}
          </DataTableScroller>
        </PagePanel>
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
