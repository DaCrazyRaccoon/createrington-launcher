import type { LibraryView } from "@/pages/library/hooks/use-library-view";
import { tileColumns } from "@/lib/trackWidths";
import { Count } from "@/components/ui/count";
import { PackTable } from "@/pages/library/components/PackTable";
import { PackTile, type PackItem } from "@/pages/library/components/PackTile";

const TILE_WIDTH = 260;

interface ShelfProps {
  title: string;
  items: PackItem[];
  view: LibraryView;
}

export function Shelf({ title, items, view }: ShelfProps) {
  return (
    <section aria-label={title} className="pt-1.5 pb-5">
      <h2 className="flex h-8 items-center gap-2 px-6 text-[13px] font-semibold whitespace-nowrap">
        {title}
        <Count>{items.length}</Count>
      </h2>
      {view === "grid" ? (
        <div
          className="grid gap-x-2 gap-y-0.5 px-4"
          style={tileColumns(TILE_WIDTH)}
        >
          {items.map((item) => (
            <PackTile key={item.key} item={item} />
          ))}
        </div>
      ) : (
        <PackTable items={items} />
      )}
    </section>
  );
}
