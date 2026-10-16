import { useState, type ReactNode } from "react";
import { Tabs } from "@createrington/ui";
import type { Library } from "@/pages/library/hooks/use-library";
import { isFailure } from "@/lib/failure";
import { nameMatches } from "@/lib/library";
import { DataTableScroller } from "@/components/ui/data-table";
import { TitledPage } from "@/components/page-frame";
import { SearchField } from "@/components/ui/search-field";
import { UnderlineTab, UnderlineTabsList } from "@/components/ui/tabs";
import { FeaturedTile } from "@/pages/library/components/FeaturedTile";
import { LibraryCard } from "@/pages/library/components/LibraryCard";

interface LibraryPageProps {
  library: Library;
  notice: ReactNode;
  onOpen: (id: string) => void;
  onRun: (id: string) => void;
  onStop: (id: string, name: string) => void;
  onInstallPack: (slug: string) => Promise<void>;
}

type Tab = "installed" | "featured";

const TABS: { id: Tab; label: string }[] = [
  { id: "installed", label: "Installed" },
  { id: "featured", label: "Featured" },
];

const INSTALL_FAILED = "The modpack could not be installed.";

const GRID =
  "grid grid-cols-[repeat(auto-fill,minmax(180px,1fr))] gap-x-4 gap-y-5 px-6 pt-4 pb-5";
const FEATURED_GRID =
  "grid grid-cols-[repeat(auto-fill,minmax(520px,1fr))] gap-x-4 gap-y-2 px-3 pt-3 pb-5";

export function LibraryPage({
  library,
  notice,
  onOpen,
  onRun,
  onStop,
  onInstallPack,
}: LibraryPageProps) {
  const [tab, setTab] = useState<Tab>("installed");
  const [search, setSearch] = useState("");
  const [creating, setCreating] = useState<string | null>(null);
  const [failed, setFailed] = useState<{
    slug: string;
    message: string;
  } | null>(null);
  const shown = (library.entries ?? []).filter((entry) =>
    nameMatches(entry.name, search),
  );
  const featured = (library.featured ?? []).filter((pack) =>
    nameMatches(pack.name, search),
  );
  const counts: Record<Tab, number | null> = {
    installed: library.entries?.length ?? null,
    featured: library.featured?.length ?? null,
  };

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

  return (
    <Tabs
      value={tab}
      className="contents"
      onValueChange={(next) => setTab(next as Tab)}
    >
      <TitledPage
        header={
          <>
            <h1 className="text-base font-semibold">Library</h1>
            <UnderlineTabsList className="ml-7">
              {TABS.map(({ id, label }) => (
                <UnderlineTab key={id} value={id}>
                  {label}
                  {counts[id] !== null && (
                    <span className="text-muted-foreground font-normal tabular-nums">
                      ({counts[id]})
                    </span>
                  )}
                </UnderlineTab>
              ))}
            </UnderlineTabsList>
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
              {tab === "installed" ? (
                <>
                  <div className={GRID}>
                    {shown.map((entry) => (
                      <LibraryCard
                        key={entry.id}
                        entry={entry}
                        gameRunning={library.playing !== null}
                        onOpen={() => onOpen(entry.id)}
                        onRun={() => onRun(entry.id)}
                        onStop={() => onStop(entry.id, entry.name)}
                      />
                    ))}
                  </div>
                  {library.entries !== null && shown.length === 0 && (
                    <p className="text-muted-foreground px-6 py-8 text-center">
                      Nothing in the library matches the search
                    </p>
                  )}
                </>
              ) : library.featuredFailed ? (
                <p className="text-muted-foreground px-6 py-8 text-center">
                  The featured modpacks cannot be loaded right now
                </p>
              ) : (
                <>
                  <div className={FEATURED_GRID}>
                    {featured.map((pack) => (
                      <FeaturedTile
                        key={pack.slug}
                        pack={pack}
                        creating={creating === pack.slug}
                        failure={
                          failed?.slug === pack.slug ? failed.message : null
                        }
                        onInstall={() => install(pack.slug)}
                        onOpen={onOpen}
                      />
                    ))}
                  </div>
                  {library.featured !== null && featured.length === 0 && (
                    <p className="text-muted-foreground px-6 py-8 text-center">
                      {library.featured.length === 0
                        ? "Nothing is featured right now"
                        : "Nothing featured matches the search"}
                    </p>
                  )}
                </>
              )}
            </DataTableScroller>
          </div>
        </section>
      </TitledPage>
    </Tabs>
  );
}
