import { useState } from "react";
import { i18n, type MessageDescriptor } from "@lingui/core";
import { msg, plural, t } from "@lingui/core/macro";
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

const SORTS: {
  id: ContentSort;
  label: MessageDescriptor;
  sortedBy: MessageDescriptor;
}[] = [
  {
    id: "relevance",
    label: msg({ message: "Relevance", context: "Sort order" }),
    sortedBy: msg`Sort by Relevance`,
  },
  {
    id: "downloads",
    label: msg({ message: "Downloads", context: "Sort order" }),
    sortedBy: msg`Sort by Downloads`,
  },
  {
    id: "newest",
    label: msg({ message: "Newest", context: "Sort order" }),
    sortedBy: msg`Sort by Newest`,
  },
  {
    id: "updated",
    label: msg({ message: "Updated", context: "Sort order" }),
    sortedBy: msg`Sort by Updated`,
  },
];

export function SortMenu({ search }: { search: Narrowable }) {
  const picked = SORTS.find((sort) => sort.id === search.sort);
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <FilterButton
          aria-label={picked ? i18n._(picked.sortedBy) : t`Sort`}
          className="w-33"
        >
          <ArrowDownWideNarrow />
          <span className="flex-1 text-left">
            {picked ? i18n._(picked.label) : ""}
          </span>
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
            {i18n._(sort.label)}
          </DropdownMenuCheckboxItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

export function FiltersButton({ search }: { search: Narrowable }) {
  const [open, setOpen] = useState(false);
  const active = search.filterCount;
  return (
    <>
      <FilterButton
        aria-label={plural(active, {
          one: "Filters, # active",
          other: "Filters, # active",
        })}
        className="w-27"
        onClick={() => {
          if (search.categoriesFailed) search.retryCategories();
          setOpen(true);
        }}
      >
        <SlidersHorizontal />
        <span className="flex-1 text-left">{t`Filters`}</span>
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
