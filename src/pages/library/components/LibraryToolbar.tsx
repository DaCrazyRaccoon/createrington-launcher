import { Button, Tabs, TabsList } from "@createrington/ui";
import { ArrowUpDown, LayoutGrid, List, type LucideIcon } from "lucide-react";
import type { LibrarySort } from "@/lib/library";
import type { LibraryView } from "@/pages/library/hooks/use-library-view";
import { SegmentTab } from "@/components/ui/tabs";

export type LibraryFilter = "all" | "installed" | "updates" | "available";

interface LibraryToolbarProps {
  filter: LibraryFilter;
  counts: Record<LibraryFilter, number | null>;
  sort: LibrarySort;
  view: LibraryView;
  onFilter: (filter: LibraryFilter) => void;
  onSort: (sort: LibrarySort) => void;
  onView: (view: LibraryView) => void;
}

const FILTERS: { id: LibraryFilter; label: string }[] = [
  { id: "all", label: "All" },
  { id: "installed", label: "Installed" },
  { id: "updates", label: "Updates" },
  { id: "available", label: "Not installed" },
];

const SORT_LABELS: Record<LibrarySort, string> = {
  recent: "Recently played",
  name: "Name",
};

const VIEWS: { id: LibraryView; label: string; icon: LucideIcon }[] = [
  { id: "grid", label: "Grid", icon: LayoutGrid },
  { id: "list", label: "List", icon: List },
];

export function LibraryToolbar({
  filter,
  counts,
  sort,
  view,
  onFilter,
  onSort,
  onView,
}: LibraryToolbarProps) {
  return (
    <div className="bg-card sticky top-0 z-30 flex items-center gap-3 px-6 pt-3.5 pb-2.5">
      <Tabs
        value={filter}
        className="contents"
        onValueChange={(next) => onFilter(next as LibraryFilter)}
      >
        <TabsList aria-label="Filter" className="h-8 p-0.5">
          {FILTERS.map(({ id, label }) => (
            <SegmentTab key={id} value={id}>
              {label}
              {counts[id] !== null && (
                <span className="text-muted-foreground font-normal tabular-nums">
                  {counts[id]}
                </span>
              )}
            </SegmentTab>
          ))}
        </TabsList>
      </Tabs>
      <div className="flex-1" />
      <Button
        variant="ghost"
        size="sm"
        onClick={() => onSort(sort === "recent" ? "name" : "recent")}
      >
        <ArrowUpDown />
        {SORT_LABELS[sort]}
      </Button>
      <Tabs
        value={view}
        className="contents"
        onValueChange={(next) => onView(next as LibraryView)}
      >
        <TabsList aria-label="View" className="h-8 p-0.5">
          {VIEWS.map(({ id, label, icon: Icon }) => (
            <SegmentTab key={id} value={id} aria-label={label} className="px-2">
              <Icon />
            </SegmentTab>
          ))}
        </TabsList>
      </Tabs>
    </div>
  );
}
