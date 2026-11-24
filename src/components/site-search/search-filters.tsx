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
import type { Narrowable } from "@/hooks/use-site-search";
import type { ContentSort } from "@/lib/contents";
import { FilterButton } from "@/components/site-search/filter-button";
import { FiltersDialog } from "@/components/site-search/filters-dialog";

const SORTS: { id: ContentSort; label: string }[] = [
  { id: "relevance", label: "Relevance" },
  { id: "downloads", label: "Downloads" },
  { id: "newest", label: "Newest" },
  { id: "updated", label: "Updated" },
];

export function SortMenu({ search }: { search: Narrowable }) {
  const label = SORTS.find((sort) => sort.id === search.sort)?.label ?? "";
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <FilterButton
          aria-label={label ? `Sort by ${label}` : "Sort"}
          className="w-33"
        >
          <ArrowDownWideNarrow />
          <span className="flex-1 text-left">{label}</span>
          <ChevronDown className="size-3.5" />
        </FilterButton>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="w-45">
        {SORTS.map((sort) => (
          <DropdownMenuCheckboxItem
            key={sort.id}
            checked={search.sort === sort.id}
            className="text-[13px]"
            onSelect={() => search.setSort(sort.id)}
          >
            {sort.label}
          </DropdownMenuCheckboxItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

export function FiltersButton({ search }: { search: Narrowable }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <FilterButton
        aria-label={`Filters, ${search.filterCount} active`}
        className="w-27"
        onClick={() => {
          if (search.categoriesFailed) search.retryCategories();
          setOpen(true);
        }}
      >
        <SlidersHorizontal />
        <span className="flex-1 text-left">Filters</span>
        <span
          aria-hidden="true"
          className={cn(
            "grid h-4.5 min-w-4.5 place-items-center rounded-full px-[5px] text-[11px] font-semibold tabular-nums",
            search.filterCount === 0
              ? "bg-muted text-muted-foreground"
              : "bg-primary text-primary-foreground",
          )}
        >
          {search.filterCount}
        </span>
      </FilterButton>
      <FiltersDialog
        search={search}
        open={open}
        onClose={() => setOpen(false)}
      />
    </>
  );
}
