import { useState } from "react";
import {
  cn,
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuTrigger,
} from "@createrington/ui";
import {
  ArrowDownWideNarrow,
  ChevronDown,
  SlidersHorizontal,
} from "lucide-react";
import type { Narrowable } from "@/pages/modpack/contents/hooks/use-add-content";
import type { ContentSort } from "@/lib/contents";
import { FilterButton } from "@/components/ui/filter-button";
import { FiltersDialog } from "@/pages/modpack/contents/components/FiltersDialog";

const SORTS: { id: ContentSort; label: string }[] = [
  { id: "relevance", label: "Relevance" },
  { id: "downloads", label: "Downloads" },
  { id: "newest", label: "Newest" },
  { id: "updated", label: "Updated" },
];

export function SortMenu({ add }: { add: Narrowable }) {
  const label = SORTS.find((sort) => sort.id === add.sort)?.label ?? "";
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <FilterButton aria-label={`Sort by ${label}`} className="w-33">
          <ArrowDownWideNarrow />
          <span className="flex-1 text-left">{label}</span>
          <ChevronDown className="size-3.5" />
        </FilterButton>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="w-45">
        {SORTS.map((sort) => (
          <DropdownMenuCheckboxItem
            key={sort.id}
            checked={add.sort === sort.id}
            className="text-[13px]"
            onSelect={() => add.setSort(sort.id)}
          >
            {sort.label}
          </DropdownMenuCheckboxItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

export function FiltersButton({ add }: { add: Narrowable }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <FilterButton
        aria-label={`Filters, ${add.filterCount} active`}
        className="w-27"
        onClick={() => {
          if (add.categoriesFailed) add.retryCategories();
          setOpen(true);
        }}
      >
        <SlidersHorizontal />
        <span className="flex-1 text-left">Filters</span>
        <span
          aria-hidden="true"
          className={cn(
            "grid h-4.5 min-w-4.5 place-items-center rounded-full px-[5px] text-[11px] font-semibold tabular-nums",
            add.filterCount === 0
              ? "bg-muted text-muted-foreground"
              : "bg-primary text-primary-foreground",
          )}
        >
          {add.filterCount}
        </span>
      </FilterButton>
      <FiltersDialog add={add} open={open} onClose={() => setOpen(false)} />
    </>
  );
}
