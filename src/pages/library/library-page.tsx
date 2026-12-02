import { useState, type ReactNode } from "react";
import { i18n, type MessageDescriptor } from "@lingui/core";
import { msg, t } from "@lingui/core/macro";
import { Button, DropdownMenuItem } from "@createrington/ui";
import { Copy, FolderOpen, Plus, SquareArrowOutUpRight } from "lucide-react";
import { useInstance } from "@/hooks/use-instance";
import { useToday } from "@/hooks/use-today";
import type { LibraryEntry } from "@/pages/library/hooks/use-library";
import { useLibraryView } from "@/pages/library/hooks/use-library-view";
import type { ImportStarted } from "@/lib/importing";
import { openInstanceFolder, type Instance } from "@/lib/instances";
import { openApplyPage } from "@/lib/launcher";
import type { FeaturedPack } from "@/lib/packs";
import { createShortcut } from "@/lib/shortcuts";
import { showFailure, showShortcutMade } from "@/components/toasts/show";
import { byRecentPlay, sorted, type LibrarySort } from "@/lib/library";
import { menuPointOf, type MenuPoint } from "@/lib/menu-point";
import { textMatches, whenLabel } from "@/lib/format";
import {
  DuplicateInstanceDialog,
  type Duplicated,
} from "@/components/duplicate-instance-dialog";
import { ContextMenu } from "@/components/ui/context-menu";
import { DataTableScroller } from "@/components/ui/data-table";
import { EmptyState, ErrorState } from "@/components/ui/empty-state";
import { PagePanel } from "@/components/ui/page-panel";
import { TitledPage } from "@/components/page-frame";
import { SearchField } from "@/components/ui/search-field";
import { AddInstanceDialog } from "@/pages/library/components/add-instance-dialog";
import { ContinueBanner } from "@/pages/library/components/continue-banner";
import {
  LibraryToolbar,
  type LibraryFilter,
} from "@/pages/library/components/library-toolbar";
import {
  RunButton,
  RunMenuItem,
} from "@/pages/library/components/pack-actions";
import { PackStatus } from "@/pages/library/components/pack-status";
import type { PackItem } from "@/pages/library/components/pack-tile";
import { Shelf } from "@/pages/library/components/shelf";

interface LibraryPageProps {
  notice: ReactNode;
  onOpen: (id: string) => void;
  onRun: (id: string) => void;
  onStop: (id: string, name: string) => void;
  onInstallPack: (pack: FeaturedPack) => Promise<void>;
  onCreated: (instance: Instance) => Promise<void>;
  onImported: (started: ImportStarted) => Promise<void>;
  onOpenSettings: () => void;
}

type ShelfId = "installed" | "updates";

const SHELVES: Record<LibraryFilter, ShelfId[]> = {
  all: ["installed"],
  updates: ["updates"],
};

const SHELF_TITLES: Record<ShelfId, MessageDescriptor> = {
  installed: msg({
    message: "Installed",
    context: "Library shelf",
    comment: "Heading of the shelf of installed instances",
  }),
  updates: msg({
    message: "Updates",
    comment: "Heading of the shelf of instances with an update",
  }),
};

const EMPTY: Record<LibraryFilter, MessageDescriptor> = {
  all: msg`No instances yet`,
  updates: msg`Everything is up to date`,
};

const NO_MATCH = msg`No results`;
const UNREAD = msg`Could not load the library.`;
const NOT_PLAYED = msg`Not played yet`;
const MS_PER_SECOND = 1000;

export function LibraryPage({
  notice,
  onOpen,
  onRun,
  onStop,
  onInstallPack,
  onCreated,
  onImported,
  onOpenSettings,
}: LibraryPageProps) {
  const { library, profile, curseforge, content } = useInstance();
  const [search, setSearch] = useState("");
  const [filter, setFilter] = useState<LibraryFilter>("all");
  const [sort, setSort] = useState<LibrarySort>("recent");
  const [adding, setAdding] = useState(false);
  const [menu, setMenu] = useState<{
    id: string;
    at: MenuPoint;
    open: boolean;
  } | null>(null);
  const [duplicating, setDuplicating] = useState<Duplicated | null>(null);
  const { view, setView } = useLibraryView();
  const today = useToday();
  const now = new Date(today);
  const gameRunning = library.playing !== null;

  const entries = library.entries ?? [];
  const updates = entries.filter((entry) => entry.behind);
  const counts: Record<LibraryFilter, number | null> = {
    all: library.entries === null ? null : entries.length,
    updates: library.entries === null ? null : updates.length,
  };

  function playedLabel(at: number | null): string {
    return at === null
      ? i18n._(NOT_PLAYED)
      : whenLabel(new Date(at * MS_PER_SECOND), now);
  }

  function run(entry: LibraryEntry) {
    if (entry.refusal === "apply") openApplyPage().catch(showFailure);
    else onRun(entry.id);
  }

  function installedItem(entry: LibraryEntry): PackItem {
    return {
      key: entry.id,
      name: entry.name,
      modpack: entry.modpack,
      about: entry.about,
      game: entry.game,
      played: playedLabel(entry.lastPlayed),
      status: (
        <PackStatus
          tone={entry.tone}
          text={entry.summary}
          progress={entry.progress}
          highlight={entry.behind && !entry.busy}
        />
      ),
      action: entry.progress === null && (
        <RunButton
          entry={entry}
          gameRunning={gameRunning}
          onRun={() => run(entry)}
          onStop={() => onStop(entry.id, entry.name)}
        />
      ),
      onOpen: () => onOpen(entry.id),
      onMenu: (event) => {
        event.preventDefault();
        setMenu({ id: entry.id, at: menuPointOf(event), open: true });
      },
    };
  }

  const menuEntry = menu
    ? entries.find((entry) => entry.id === menu.id)
    : undefined;

  function matching<T extends { name: string }>(items: T[]): T[] {
    return items.filter((item) => textMatches(search, item.name));
  }

  const items: Record<ShelfId, PackItem[]> = {
    installed: matching(sorted(entries, sort)).map(installedItem),
    updates: matching(sorted(updates, sort)).map(installedItem),
  };
  const shelves = SHELVES[filter].filter((id) => items[id].length > 0);
  const loaded = library.entries !== null;
  const searching = search.trim() !== "";
  const recent =
    !searching && filter === "all"
      ? byRecentPlay(entries).find((entry) => entry.lastPlayed !== null)
      : undefined;

  function created(instance: Instance) {
    setAdding(false);
    return onCreated(instance);
  }

  function imported(started: ImportStarted) {
    setAdding(false);
    return onImported(started);
  }

  return (
    <TitledPage
      header={
        <>
          <h1 className="text-base font-semibold">{t`Library`}</h1>
          <div className="flex-1" />
          <SearchField
            value={search}
            label={t`Search the library`}
            className="w-55"
            onChange={setSearch}
          />
          <Button
            variant="outline"
            size="sm"
            className="ml-2"
            onClick={() => setAdding(true)}
          >
            <Plus />
            {t({ message: "Add", comment: "Button: adds an instance" })}
          </Button>
        </>
      }
      notice={notice}
    >
      <PagePanel label={t`Library`}>
        <DataTableScroller>
          {recent && (
            <ContinueBanner
              entry={recent}
              played={playedLabel(recent.lastPlayed)}
              gameRunning={gameRunning}
              onOpen={() => onOpen(recent.id)}
              onRun={() => run(recent)}
              onStop={() => onStop(recent.id, recent.name)}
            />
          )}
          <LibraryToolbar
            filter={filter}
            counts={counts}
            sort={sort}
            view={view}
            onFilter={setFilter}
            onSort={setSort}
            onView={setView}
          />
          {library.failed ? (
            <ErrorState error={library.error} onRetry={library.retry}>
              {i18n._(UNREAD)}
            </ErrorState>
          ) : !loaded ? (
            SHELVES[filter].map((id) => (
              <Shelf
                key={id}
                title={i18n._(SHELF_TITLES[id])}
                items={null}
                view={view}
              />
            ))
          ) : shelves.length === 0 ? (
            <EmptyState>
              {i18n._(searching ? NO_MATCH : EMPTY[filter])}
            </EmptyState>
          ) : (
            shelves.map((id) => (
              <Shelf
                key={id}
                title={i18n._(SHELF_TITLES[id])}
                items={items[id]}
                view={view}
              />
            ))
          )}
        </DataTableScroller>
      </PagePanel>
      <ContextMenu
        at={menuEntry && menu?.open ? menu.at : null}
        label={menuEntry?.name ?? t`Instance`}
        onClose={() => setMenu((shown) => shown && { ...shown, open: false })}
      >
        {menuEntry && (
          <>
            <RunMenuItem
              entry={menuEntry}
              gameRunning={gameRunning}
              onRun={() => run(menuEntry)}
              onStop={() => onStop(menuEntry.id, menuEntry.name)}
            />
            <DropdownMenuItem
              onSelect={() =>
                createShortcut(menuEntry.id, menuEntry.name)
                  .then(showShortcutMade)
                  .catch(showFailure)
              }
            >
              <SquareArrowOutUpRight />
              {t`Create shortcut`}
            </DropdownMenuItem>
            <DropdownMenuItem
              onSelect={() =>
                openInstanceFolder(menuEntry.id).catch(showFailure)
              }
            >
              <FolderOpen />
              {t({
                message: "Files",
                comment: "Menu item: opens the instance's folder",
              })}
            </DropdownMenuItem>
            <DropdownMenuItem
              disabled={menuEntry.busy}
              onSelect={() =>
                setDuplicating({ id: menuEntry.id, name: menuEntry.name })
              }
            >
              <Copy />
              {t({
                message: "Duplicate",
                comment: "Menu item: copies the instance",
              })}
            </DropdownMenuItem>
          </>
        )}
      </ContextMenu>
      <DuplicateInstanceDialog
        instance={duplicating}
        onClose={() => setDuplicating(null)}
      />
      <AddInstanceDialog
        open={adding}
        featured={library.featured}
        featuredFailed={library.featuredFailed}
        membership={profile.membership}
        curseforge={curseforge}
        content={content}
        onInstallPack={onInstallPack}
        onCreated={created}
        onImported={imported}
        onClose={() => setAdding(false)}
        onOpenSettings={() => {
          setAdding(false);
          onOpenSettings();
        }}
      />
    </TitledPage>
  );
}
