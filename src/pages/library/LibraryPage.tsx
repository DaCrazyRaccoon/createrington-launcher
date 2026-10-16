import { useState, type ReactNode } from "react";
import type { Library } from "@/pages/library/hooks/use-library";
import { nameMatches } from "@/lib/library";
import { DataTableScroller } from "@/components/ui/data-table";
import { TitledPage } from "@/components/page-frame";
import { SearchField } from "@/components/ui/search-field";
import { LibraryCard } from "@/pages/library/components/LibraryCard";

interface LibraryPageProps {
  library: Library;
  notice: ReactNode;
  onOpen: (id: string) => void;
  onRun: (id: string) => void;
  onStop: (id: string, name: string) => void;
}

const GRID =
  "grid grid-cols-[repeat(auto-fill,minmax(180px,1fr))] gap-x-4 gap-y-5 px-6 pt-4 pb-5";

export function LibraryPage({
  library,
  notice,
  onOpen,
  onRun,
  onStop,
}: LibraryPageProps) {
  const [search, setSearch] = useState("");
  const shown = (library.entries ?? []).filter((entry) =>
    nameMatches(entry.name, search),
  );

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
          </DataTableScroller>
        </div>
      </section>
    </TitledPage>
  );
}
