import { i18n, type MessageDescriptor } from "@lingui/core";
import { msg, t } from "@lingui/core/macro";
import { useMemo, useRef, useState, type ReactNode } from "react";
import { Button, cn, DropdownMenuItem } from "@createrington/ui";
import { Copy, Play, RefreshCw, SquareArrowOutUpRight } from "lucide-react";
import { useInstance } from "@/hooks/use-instance";
import type { Instance } from "@/lib/instances";
import { BUSY_HINT, PLAYING_HINT } from "@/lib/main-action";
import {
  isInFilter,
  serverMatches,
  starredFirst,
  type ServerFilter,
  type ServerRow,
} from "@/lib/servers";
import { menuPointOf, type MenuPoint } from "@/lib/menu-point";
import { createShortcut } from "@/lib/shortcuts";
import {
  showFailure,
  showSaved,
  showShortcutMade,
} from "@/components/toasts/show";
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
} from "@/pages/servers/components/join-server-dialog";
import {
  LoadingServerList,
  ServerList,
} from "@/pages/servers/components/server-list";
import { TabbedHeader, TitledPage } from "@/components/page-frame";
import { Tabs, UnderlineTab } from "@/components/ui/tabs";

interface ServersPageProps {
  notice: ReactNode;
  onJoin: (instance: string, server: string) => void;
}

const TABS: { id: ServerFilter; label: MessageDescriptor }[] = [
  {
    id: "all",
    label: msg({
      message: "All",
      context: "Servers tab",
      comment: "Tab: every server",
    }),
  },
  { id: "starred", label: msg`Starred` },
  {
    id: "online",
    label: msg({ message: "Online", comment: "Tab: the servers that answer" }),
  },
  {
    id: "offline",
    label: msg({
      message: "Offline",
      comment: "Tab: the servers that do not answer",
    }),
  },
];

export function ServersPage({ notice, onJoin }: ServersPageProps) {
  const { servers, action } = useInstance();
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
  const reason = action.playing
    ? i18n._(PLAYING_HINT)
    : action.busy
      ? i18n._(BUSY_HINT)
      : null;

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
      .then(() => showSaved(t`Address copied`, row.key))
      .catch(showFailure);
  }

  function changeTab(next: ServerFilter) {
    setTab(next);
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
          <TabbedHeader
            title={t`Servers`}
            tabs={TABS.map(({ id, label }, index) => (
              <UnderlineTab key={id} value={id}>
                {i18n._(label)}
                {rows !== null && <Count>{counts[index]}</Count>}
              </UnderlineTab>
            ))}
          >
            <SearchField
              value={search}
              label={t`Search the servers`}
              className="flex-1"
              inputClassName="@min-[830px]:w-55"
              onChange={changeSearch}
            />
            <Hint text={t`Refresh`} side="bottom">
              <Button
                variant="outline"
                size="sm"
                aria-label={t`Refresh the servers`}
                aria-disabled={servers.refreshing || undefined}
                onClick={servers.refresh}
              >
                <RefreshCw
                  className={cn(servers.refreshing && "animate-spin")}
                />
              </Button>
            </Hint>
          </TabbedHeader>
        }
        notice={notice}
      >
        <PagePanel label={t`Servers`}>
          <DataTableScroller ref={scroller}>
            {servers.failed ? (
              <ErrorState error={servers.error} onRetry={servers.retry}>
                {t`Could not load the servers.`}
              </ErrorState>
            ) : loading ? (
              <LoadingServerList />
            ) : rows !== null && rows.length === 0 ? (
              <EmptyState title={t`No servers yet`}>
                {t`Add a server in the game to see it here.`}
              </EmptyState>
            ) : shown.length === 0 ? (
              <EmptyState>{t`No results`}</EmptyState>
            ) : (
              <ServerList
                rows={shown}
                reason={reason}
                instancesOf={instancesOf}
                onStar={(row) => servers.star(row.key)}
                onJoin={(row) => pickFor(row, "join")}
                onMenu={(row, event) => {
                  event.preventDefault();
                  setMenu({ row, at: menuPointOf(event), open: true });
                }}
              />
            )}
          </DataTableScroller>
        </PagePanel>
      </TitledPage>
      <ContextMenu
        at={menu?.open ? menu.at : null}
        label={menu?.row.name ?? t`Server`}
        onClose={() => setMenu((shown) => shown && { ...shown, open: false })}
      >
        {menu && (
          <>
            <DropdownMenuItem
              disabled={reason !== null}
              onSelect={() => pickFor(menu.row, "join")}
            >
              <Play />
              {t`Join`}
            </DropdownMenuItem>
            <DropdownMenuItem onSelect={() => pickFor(menu.row, "shortcut")}>
              <SquareArrowOutUpRight />
              {t`Create shortcut`}
            </DropdownMenuItem>
            <DropdownMenuItem onSelect={() => copyAddress(menu.row)}>
              <Copy />
              {t`Copy address`}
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
