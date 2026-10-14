import {
  Button,
  Checkbox,
  cn,
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuTrigger,
  Popover,
  PopoverContent,
  PopoverTrigger,
  Tabs,
  TabsList,
  TabsTrigger,
} from "@createrington/ui";
import {
  ArrowDownWideNarrow,
  ChevronDown,
  SlidersHorizontal,
} from "lucide-react";
import type { AddContent } from "../hooks/use-add-content";
import type { ContentEnvironment, ContentSort } from "../lib/contents";

const SORTS: { id: ContentSort; label: string }[] = [
  { id: "relevance", label: "Relevance" },
  { id: "downloads", label: "Downloads" },
  { id: "newest", label: "Newest" },
  { id: "updated", label: "Updated" },
];

const ENVIRONMENTS: { id: ContentEnvironment | "any"; label: string }[] = [
  { id: "any", label: "Any" },
  { id: "client", label: "Client" },
  { id: "server", label: "Server" },
];

const CONTROL =
  "border-input dark:bg-input/30 dark:hover:bg-input/50 dark:data-[state=open]:bg-input/50 flex h-8 shrink-0 items-center gap-[7px] rounded-md border pr-[9px] pl-2.5 text-[13px] whitespace-nowrap shadow-xs outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50 [&_svg]:shrink-0";

const HEADING =
  "text-muted-foreground px-2 pt-1.5 pb-1 text-xs font-semibold tracking-wider uppercase";

export function SortMenu({ add }: { add: AddContent }) {
  const label = SORTS.find((sort) => sort.id === add.sort)?.label ?? "";
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <button
          type="button"
          aria-label={`Sort by ${label}`}
          className={cn(CONTROL, "w-33")}
        >
          <ArrowDownWideNarrow className="text-muted-foreground size-[15px]" />
          <span className="flex-1 text-left">{label}</span>
          <ChevronDown className="text-muted-foreground size-3.5" />
        </button>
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

function CategoryList({ add }: { add: AddContent }) {
  if (add.categoriesFailed) {
    return (
      <p className="text-muted-foreground px-2 py-1.5 text-[13px]">
        Categories are not available.
      </p>
    );
  }
  if (!add.categoryList) {
    return (
      <p className="text-muted-foreground px-2 py-1.5 text-[13px]">
        Loading categories
      </p>
    );
  }
  return (
    <>
      {add.categoryList.map((category) => {
        const checked = add.picked.has(category.id);
        const full = add.pickedFull && !checked;
        return (
          <label
            key={category.id}
            className={cn(
              "flex h-7.5 shrink-0 items-center gap-2.5 rounded-sm pr-2 text-[13px]",
              category.parentId ? "pl-8.5" : "pl-2",
              full
                ? "text-muted-foreground"
                : "hover:bg-accent/50 cursor-pointer",
            )}
          >
            <Checkbox
              checked={checked}
              disabled={full}
              onCheckedChange={() => add.toggleCategory(category.id)}
            />
            <span className="truncate">{category.name}</span>
          </label>
        );
      })}
    </>
  );
}

export function FiltersButton({ add }: { add: AddContent }) {
  return (
    <Popover
      onOpenChange={(open) => {
        if (open && add.categoriesFailed) add.retryCategories();
      }}
    >
      <PopoverTrigger asChild>
        <button
          type="button"
          aria-label={`Filters, ${add.filterCount} active`}
          className={cn(CONTROL, "w-27")}
        >
          <SlidersHorizontal className="text-muted-foreground size-[15px]" />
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
        </button>
      </PopoverTrigger>
      <PopoverContent
        aria-label="Filters"
        align="end"
        sideOffset={6}
        collisionPadding={8}
        className="flex max-h-105 w-75 flex-col rounded-lg p-0 text-sm"
      >
        <div className="border-border flex h-11 shrink-0 items-center justify-between border-b pr-2 pl-3.5">
          <p className="font-semibold">Filters</p>
          <Button
            variant="ghost"
            size="sm"
            className={cn(
              "text-muted-foreground h-7 px-2 text-[13px]",
              add.filterCount === 0 && "invisible",
            )}
            onClick={add.clearFilters}
          >
            Clear
          </Button>
        </div>
        <div className="flex min-h-0 flex-col overflow-y-auto px-1.5 pt-1.5 pb-2">
          {add.environmentOn && (
            <>
              <p className={HEADING}>Environment</p>
              <Tabs
                value={add.environment ?? "any"}
                className="contents"
                onValueChange={(next) =>
                  add.setEnvironment(
                    next === "any" ? null : (next as ContentEnvironment),
                  )
                }
              >
                <TabsList
                  aria-label="Environment"
                  className="mx-2 mb-2 grid h-8 shrink-0 grid-cols-3 p-0.5"
                >
                  {ENVIRONMENTS.map((environment) => (
                    <TabsTrigger
                      key={environment.id}
                      value={environment.id}
                      className="h-7 text-[13px]"
                    >
                      {environment.label}
                    </TabsTrigger>
                  ))}
                </TabsList>
              </Tabs>
            </>
          )}
          <p className={HEADING}>Categories</p>
          <CategoryList add={add} />
        </div>
      </PopoverContent>
    </Popover>
  );
}
