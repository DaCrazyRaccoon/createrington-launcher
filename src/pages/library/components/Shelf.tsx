import { Skeleton } from "@createrington/ui";
import type { LibraryView } from "@/pages/library/hooks/use-library-view";
import { tileColumns } from "@/lib/trackWidths";
import { Count } from "@/components/ui/count";
import { PackTable } from "@/pages/library/components/PackTable";
import { PackTile, type PackItem } from "@/pages/library/components/PackTile";

const TILE_WIDTH = 260;
const LOADING_TILES = 6;

interface ShelfProps {
  title: string;
  items: PackItem[] | null;
  view: LibraryView;
}

function LoadingTile() {
  return (
    <div className="flex min-w-0 items-center gap-3 p-2">
      <Skeleton className="size-13 shrink-0 rounded-md" />
      <div className="flex min-w-0 flex-1 flex-col gap-0.5">
        <div className="flex h-[1.25em] items-center text-sm">
          <Skeleton className="h-3.5 w-32" />
        </div>
        <div className="flex h-4 items-center">
          <Skeleton className="h-3 w-24" />
        </div>
        <div className="flex h-4 items-center">
          <Skeleton className="h-3 w-16" />
        </div>
      </div>
    </div>
  );
}

export function Shelf({ title, items, view }: ShelfProps) {
  return (
    <section
      aria-label={title}
      aria-busy={items === null}
      className="pt-1.5 pb-5"
    >
      <h2 className="flex h-8 items-center gap-2 px-6 text-[13px] font-semibold whitespace-nowrap">
        {title}
        {items && <Count>{items.length}</Count>}
      </h2>
      {view === "grid" ? (
        <div
          className="grid gap-x-2 gap-y-0.5 px-4"
          style={tileColumns(TILE_WIDTH)}
        >
          {items
            ? items.map((item) => <PackTile key={item.key} item={item} />)
            : Array.from({ length: LOADING_TILES }, (_, index) => (
                <LoadingTile key={index} />
              ))}
        </div>
      ) : (
        <PackTable items={items} />
      )}
    </section>
  );
}
