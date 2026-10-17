import { useState, type ReactNode } from "react";
import { useToday } from "@/hooks/use-today";
import type {
  FeaturedEntry,
  Library,
  LibraryEntry,
} from "@/pages/library/hooks/use-library";
import { useLibraryView } from "@/pages/library/hooks/use-library-view";
import { isFailure } from "@/lib/failure";
import {
  byName,
  byRecentPlay,
  gameLine,
  nameMatches,
  sorted,
  type LibrarySort,
} from "@/lib/library";
import { modpackOfOffer } from "@/lib/modpack";
import { whenLabel } from "@/lib/when";
import { DataTableScroller } from "@/components/ui/data-table";
import { TitledPage } from "@/components/page-frame";
import { SearchField } from "@/components/ui/search-field";
import { ContinueBanner } from "@/pages/library/components/ContinueBanner";
import {
  LibraryToolbar,
  type LibraryFilter,
} from "@/pages/library/components/LibraryToolbar";
import {
  InstallButton,
  RunButton,
} from "@/pages/library/components/PackActions";
import { PackStatus } from "@/pages/library/components/PackStatus";
import type { PackItem } from "@/pages/library/components/PackTile";
import { Shelf } from "@/pages/library/components/Shelf";

interface LibraryPageProps {
  library: Library;
  notice: ReactNode;
  onOpen: (id: string) => void;
  onRun: (id: string) => void;
  onStop: (id: string, name: string) => void;
  onInstallPack: (slug: string) => Promise<void>;
}

type ShelfId = "installed" | "updates" | "available";

const SHELVES: Record<LibraryFilter, ShelfId[]> = {
  all: ["installed", "available"],
  installed: ["installed"],
  updates: ["updates"],
  available: ["available"],
};

const SHELF_TITLES: Record<ShelfId, string> = {
  installed: "Installed",
  updates: "Updates ready",
  available: "Available from Createrington",
};

const EMPTY: Record<LibraryFilter, string> = {
  all: "The library is empty",
  installed: "Nothing is installed yet",
  updates: "Every modpack is up to date",
  available: "Every modpack is installed",
};

const NO_MATCH = "Nothing in the library matches the search";
const UNAVAILABLE = "The Createrington modpacks cannot be loaded right now";
const NOT_PLAYED = "Not played yet";
const NOT_INSTALLED = "Not installed";
const INSTALL_FAILED = "The modpack could not be installed.";
const MS_PER_SECOND = 1000;

export function LibraryPage({
  library,
  notice,
  onOpen,
  onRun,
  onStop,
  onInstallPack,
}: LibraryPageProps) {
  const [search, setSearch] = useState("");
  const [filter, setFilter] = useState<LibraryFilter>("all");
  const [sort, setSort] = useState<LibrarySort>("recent");
  const { view, setView } = useLibraryView();
  const [creating, setCreating] = useState<string | null>(null);
  const [failed, setFailed] = useState<{
    slug: string;
    message: string;
  } | null>(null);
  const today = useToday();
  const now = new Date(today);
  const gameRunning = library.playing !== null;

  const entries = library.entries ?? [];
  const available = byName(
    (library.featured ?? []).filter((pack) => !pack.instance),
  );
  const updates = entries.filter((entry) => entry.action === "update");
  const counts: Record<LibraryFilter, number | null> = {
    all: library.entries === null ? null : entries.length + available.length,
    installed: library.entries === null ? null : entries.length,
    updates: library.entries === null ? null : updates.length,
    available: library.featured === null ? null : available.length,
  };

  function playedLabel(at: number | null): string {
    return at === null
      ? NOT_PLAYED
      : whenLabel(new Date(at * MS_PER_SECOND), now);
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
          highlight={entry.action === "update" && !entry.busy}
        />
      ),
      action: entry.progress === null && (
        <RunButton
          entry={entry}
          gameRunning={gameRunning}
          onRun={() => onRun(entry.id)}
          onStop={() => onStop(entry.id, entry.name)}
        />
      ),
      onOpen: () => onOpen(entry.id),
    };
  }

  function availableItem(pack: FeaturedEntry): PackItem {
    const failure = failed?.slug === pack.slug ? failed.message : null;
    return {
      key: pack.slug,
      name: pack.name,
      modpack: modpackOfOffer(pack.name, pack.iconUrl),
      about: pack.summary,
      game: gameLine(pack.game),
      played: null,
      status: (
        <PackStatus
          tone="missing"
          text={failure ?? NOT_INSTALLED}
          failed={failure !== null}
        />
      ),
      action: (
        <InstallButton
          name={pack.name}
          creating={creating === pack.slug}
          onInstall={() => install(pack.slug)}
        />
      ),
    };
  }

  function install(slug: string) {
    setCreating(slug);
    setFailed(null);
    onInstallPack(slug)
      .catch((error: unknown) =>
        setFailed({
          slug,
          message: isFailure(error) ? error.message : INSTALL_FAILED,
        }),
      )
      .finally(() => setCreating(null));
  }

  function matching<T extends { name: string }>(items: T[]): T[] {
    return items.filter((item) => nameMatches(item.name, search));
  }

  const items: Record<ShelfId, PackItem[]> = {
    installed: matching(sorted(entries, sort)).map(installedItem),
    updates: matching(sorted(updates, sort)).map(installedItem),
    available: matching(available).map(availableItem),
  };
  const unavailable = library.featuredFailed;
  const shelves = SHELVES[filter].filter(
    (id) => items[id].length > 0 || (id === "available" && unavailable),
  );
  const loaded =
    library.entries !== null &&
    (library.featured !== null ||
      unavailable ||
      !SHELVES[filter].includes("available"));
  const searching = search.trim() !== "";
  const recent =
    !searching && (filter === "all" || filter === "installed")
      ? byRecentPlay(entries).find((entry) => entry.lastPlayed !== null)
      : undefined;

  return (
    <TitledPage
      header={
        <>
          <h1 className="text-base font-semibold">Library</h1>
          <div className="flex-1" />
          <SearchField
            value={search}
            label="Search the library"
            className="w-55"
            onChange={setSearch}
          />
        </>
      }
      notice={notice}
    >
      <section aria-label="Library" className="relative flex min-h-0 flex-1">
        <div className="bg-card border-border flex min-w-0 flex-1 flex-col overflow-hidden border-t">
          <DataTableScroller>
            {recent && (
              <ContinueBanner
                entry={recent}
                played={playedLabel(recent.lastPlayed)}
                gameRunning={gameRunning}
                onOpen={() => onOpen(recent.id)}
                onRun={() => onRun(recent.id)}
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
            {shelves.map((id) => (
              <Shelf
                key={id}
                title={SHELF_TITLES[id]}
                items={items[id]}
                view={view}
                failure={id === "available" && unavailable ? UNAVAILABLE : null}
              />
            ))}
            {loaded && shelves.length === 0 && (
              <p className="text-muted-foreground px-6 py-8 text-center">
                {searching ? NO_MATCH : EMPTY[filter]}
              </p>
            )}
          </DataTableScroller>
        </div>
      </section>
    </TitledPage>
  );
}
