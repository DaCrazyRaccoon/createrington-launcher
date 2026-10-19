import { useState, type ReactNode } from "react";
import {
  Button,
  Checkbox,
  cn,
  Dialog,
  DialogDescription,
  DialogHeader,
  DialogTitle,
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuTrigger,
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
  Switch,
} from "@createrington/ui";
import {
  ArrowDownWideNarrow,
  ChevronDown,
  LoaderCircle,
  SlidersHorizontal,
} from "lucide-react";
import type { Narrowable } from "@/pages/modpack/contents/hooks/use-add-content";
import { useResultCount } from "@/pages/modpack/contents/hooks/use-result-count";
import {
  activeFilters,
  CATEGORIES_MAX,
  categoryGroups,
  filtersFor,
  LOADER_LABELS,
  NO_NARROWING,
  resultCount,
  SITE_LABELS,
  targetLabel,
  type ContentAge,
  type ContentEnvironment,
  type ContentKind,
  type ContentSort,
  type Narrowing,
} from "@/lib/contents";
import { keepOpenOnTitleBar } from "@/lib/titleBar";
import { DialogContent } from "@/components/ui/dialog";

const SORTS: { id: ContentSort; label: string }[] = [
  { id: "relevance", label: "Relevance" },
  { id: "downloads", label: "Downloads" },
  { id: "newest", label: "Newest" },
  { id: "updated", label: "Updated" },
];

const ANY = "any";

const ENVIRONMENTS: { id: ContentEnvironment | typeof ANY; label: string }[] = [
  { id: ANY, label: "Any" },
  { id: "client", label: "Client" },
  { id: "server", label: "Server" },
];

const AGES: { id: ContentAge | typeof ANY; label: string }[] = [
  { id: ANY, label: "Any time" },
  { id: "week", label: "Past week" },
  { id: "month", label: "Past month" },
  { id: "quarter", label: "Past 3 months" },
  { id: "year", label: "Past year" },
];

const LICENSES: { id: string; label: string }[] = [
  { id: ANY, label: "Any license" },
  { id: "MIT", label: "MIT" },
  { id: "Apache-2.0", label: "Apache 2.0" },
  { id: "GPL-3.0-only", label: "GPL 3.0" },
  { id: "GPL-3.0-or-later", label: "GPL 3.0 or later" },
  { id: "LGPL-3.0-only", label: "LGPL 3.0" },
  { id: "LGPL-3.0-or-later", label: "LGPL 3.0 or later" },
  { id: "MPL-2.0", label: "MPL 2.0" },
  { id: "CC0-1.0", label: "CC0 1.0" },
  { id: "LicenseRef-All-Rights-Reserved", label: "All rights reserved" },
];

const KIND_NAMES: Record<ContentKind, string> = {
  mod: "Mods",
  resourcepack: "Resource packs",
  shader: "Shaders",
  modpack: "Modpacks",
};

const PACK_LOADERS: { id: string; label: string }[] = [
  { id: ANY, label: "Any" },
  { id: "neoforge", label: LOADER_LABELS.neoforge },
  { id: "forge", label: LOADER_LABELS.forge },
  { id: "fabric", label: LOADER_LABELS.fabric },
  { id: "quilt", label: LOADER_LABELS.quilt },
];

const CONTROL =
  "border-input dark:bg-input/30 dark:hover:bg-input/50 dark:data-[state=open]:bg-input/50 flex h-8 shrink-0 items-center gap-[7px] rounded-md border pr-[9px] pl-2.5 text-[13px] whitespace-nowrap shadow-xs outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50 [&_svg]:shrink-0";

export function SortMenu({ add }: { add: Narrowable }) {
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

export function Field({
  label,
  children,
}: {
  label: string;
  children: ReactNode;
}) {
  return (
    <div className="flex flex-col gap-2">
      <span className="text-[13px] font-medium">{label}</span>
      {children}
    </div>
  );
}

export function Choice<T extends string>({
  label,
  value,
  options,
  placeholder,
  disabled,
  onChange,
}: {
  label: string;
  value: T;
  options: { id: T; label: string }[];
  placeholder?: string;
  disabled?: boolean;
  onChange: (value: T) => void;
}) {
  return (
    <Field label={label}>
      <Select
        value={value}
        disabled={disabled}
        onValueChange={(next) => onChange(next as T)}
      >
        <SelectTrigger size="sm" aria-label={label} className="w-full">
          <SelectValue placeholder={placeholder} />
        </SelectTrigger>
        <SelectContent>
          {options.map((option) => (
            <SelectItem key={option.id} value={option.id}>
              {option.label}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
    </Field>
  );
}

function Categories({
  add,
  draft,
  onToggle,
}: {
  add: Narrowable;
  draft: Narrowing;
  onToggle: (id: string) => void;
}) {
  if (add.categoriesFailed || !add.categoryList) {
    return (
      <p className="text-muted-foreground text-[13px]">
        {add.categoriesFailed
          ? "Categories are not available."
          : "Loading categories"}
      </p>
    );
  }
  const full = draft.categories.length >= CATEGORIES_MAX;
  return (
    <div className="columns-3 gap-x-4">
      {categoryGroups(add.categoryList).map((group) => (
        <div key={group[0].id} className="break-inside-avoid">
          {group.map((category) => {
            const checked = draft.categories.includes(category.id);
            const disabled = full && !checked;
            return (
              <label
                key={category.id}
                className={cn(
                  "flex h-7.5 items-center gap-2.5 rounded-sm pr-1.5 text-[13px]",
                  category.parentId ? "pl-8" : "pl-1.5",
                  disabled
                    ? "text-muted-foreground"
                    : "hover:bg-accent/50 cursor-pointer",
                )}
              >
                <Checkbox
                  checked={checked}
                  disabled={disabled}
                  onCheckedChange={() => onToggle(category.id)}
                />
                <span className="truncate">{category.name}</span>
              </label>
            );
          })}
        </div>
      ))}
    </div>
  );
}

function FiltersDialog({
  add,
  open,
  onClose,
}: {
  add: Narrowable;
  open: boolean;
  onClose: () => void;
}) {
  const [draft, setDraft] = useState(add.narrowing);
  const [opened, setOpened] = useState(false);
  if (open !== opened) {
    setOpened(open);
    if (open) setDraft(add.narrowing);
  }
  const count = useResultCount(open, draft, add.countWith);
  const modrinth = add.site === "modrinth";
  const modpacks = add.kind === "modpack";
  const drafted = activeFilters(filtersFor(draft, null, add.site, add.kind));
  const target = add.target ? ` for ${targetLabel(add.target)}` : "";
  const versions = [
    { id: ANY, label: "Any" },
    ...(add.minecraftVersions ?? []).map((id) => ({ id, label: id })),
  ];
  const edit = (patch: Partial<Narrowing>) =>
    setDraft((now) => ({ ...now, ...patch }));
  const toggle = (id: string) =>
    setDraft((now) => ({
      ...now,
      categories: now.categories.includes(id)
        ? now.categories.filter((picked) => picked !== id)
        : now.categories.length < CATEGORIES_MAX
          ? [...now.categories, id]
          : now.categories,
    }));

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (!next) onClose();
      }}
    >
      <DialogContent
        className="flex flex-col gap-0 p-0 text-sm sm:max-w-160"
        onInteractOutside={keepOpenOnTitleBar}
      >
        <DialogHeader className="border-border gap-1 border-b py-4 pr-12 pl-5">
          <DialogTitle className="text-base">Filters</DialogTitle>
          <DialogDescription className="text-[13px]">
            {KIND_NAMES[add.kind]} on {SITE_LABELS[add.site]}
            {target}
          </DialogDescription>
        </DialogHeader>
        <div className="flex min-h-0 flex-col gap-5 overflow-y-auto px-5 pt-4 pb-5">
          {modpacks && (
            <div className="grid grid-cols-2 gap-x-6 gap-y-4">
              <Choice
                label="Loader"
                value={draft.loader ?? ANY}
                options={PACK_LOADERS}
                onChange={(next) =>
                  edit({ loader: next === ANY ? null : next })
                }
              />
              <Choice
                label="Minecraft version"
                value={draft.minecraftVersion ?? ANY}
                options={versions}
                onChange={(next) =>
                  edit({ minecraftVersion: next === ANY ? null : next })
                }
              />
            </div>
          )}
          {modrinth && (
            <div className="grid grid-cols-2 gap-x-6 gap-y-4">
              {add.kind === "mod" && (
                <Choice
                  label="Environment"
                  value={draft.environment ?? ANY}
                  options={ENVIRONMENTS}
                  onChange={(next) =>
                    edit({ environment: next === ANY ? null : next })
                  }
                />
              )}
              <Choice
                label="Updated within"
                value={draft.updatedWithin ?? ANY}
                options={AGES}
                onChange={(next) =>
                  edit({ updatedWithin: next === ANY ? null : next })
                }
              />
              <Choice
                label="License"
                value={draft.license ?? ANY}
                options={LICENSES}
                onChange={(next) =>
                  edit({ license: next === ANY ? null : next })
                }
              />
              <label className="flex h-8 cursor-pointer items-center gap-2.5 self-end text-[13px]">
                <Switch
                  checked={draft.openSource}
                  onCheckedChange={(on) => edit({ openSource: on })}
                />
                Open source only
              </label>
            </div>
          )}
          <div className="flex flex-col gap-2">
            <div className="flex items-baseline justify-between">
              <span className="text-[13px] font-medium">Categories</span>
              <span className="text-muted-foreground text-xs tabular-nums">
                {draft.categories.length} of {CATEGORIES_MAX} picked
              </span>
            </div>
            <Categories add={add} draft={draft} onToggle={toggle} />
          </div>
        </div>
        <div className="border-border flex shrink-0 items-center gap-2 border-t px-5 pt-3 pb-4">
          <Button
            variant="ghost"
            size="sm"
            className="mr-auto"
            disabled={drafted === 0}
            onClick={() => setDraft(NO_NARROWING)}
          >
            Clear all
          </Button>
          <Button variant="outline" onClick={onClose}>
            Cancel
          </Button>
          <Button
            className="w-44 tabular-nums"
            disabled={count.loading}
            onClick={() => {
              add.narrow(draft);
              onClose();
            }}
          >
            {count.loading ? (
              <LoaderCircle
                aria-label="Counting results"
                className="animate-spin"
              />
            ) : (
              <>
                Apply
                {count.total !== null && (
                  <span>({resultCount(count.total, add.site)})</span>
                )}
              </>
            )}
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}

export function FiltersButton({ add }: { add: Narrowable }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button
        type="button"
        aria-label={`Filters, ${add.filterCount} active`}
        className={cn(CONTROL, "w-27")}
        onClick={() => {
          if (add.categoriesFailed) add.retryCategories();
          setOpen(true);
        }}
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
      <FiltersDialog add={add} open={open} onClose={() => setOpen(false)} />
    </>
  );
}
