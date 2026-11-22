import { useState } from "react";
import {
  Button,
  Checkbox,
  cn,
  Dialog,
  DialogDescription,
  DialogTitle,
  Switch,
} from "@createrington/ui";
import { LoaderCircle } from "lucide-react";
import type { Narrowable } from "@/hooks/use-site-search";
import { useResultCount } from "@/hooks/use-result-count";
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
  type Narrowing,
} from "@/lib/contents";
import { keepOpenOnTitleBar } from "@/lib/titleBar";
import { DialogContent, DialogTop } from "@/components/ui/dialog";
import { RowLabel } from "@/components/ui/row";
import { Choice } from "@/components/filter-fields";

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

function Categories({
  search,
  draft,
  onToggle,
}: {
  search: Narrowable;
  draft: Narrowing;
  onToggle: (id: string) => void;
}) {
  if (search.categoriesFailed || !search.categoryList) {
    return (
      <p className="text-muted-foreground text-[13px]">
        {search.categoriesFailed
          ? "Categories are not available."
          : "Loading categories"}
      </p>
    );
  }
  const full = draft.categories.length >= CATEGORIES_MAX;
  return (
    <div className="columns-3 gap-x-4">
      {categoryGroups(search.categoryList).map((group) => (
        <div key={group[0].id} className="break-inside-avoid">
          {group.map((category) => {
            const checked = draft.categories.includes(category.id);
            const disabled = full && !checked;
            return (
              <RowLabel
                key={category.id}
                disabled={disabled}
                className={cn(
                  "h-7.5 gap-2.5 rounded-sm pr-1.5 text-[13px]",
                  category.parentId ? "pl-8" : "pl-1.5",
                  disabled && "text-muted-foreground",
                )}
              >
                <Checkbox
                  checked={checked}
                  disabled={disabled}
                  onCheckedChange={() => onToggle(category.id)}
                />
                <span className="truncate">{category.name}</span>
              </RowLabel>
            );
          })}
        </div>
      ))}
    </div>
  );
}

export function FiltersDialog({
  search,
  open,
  onClose,
}: {
  search: Narrowable;
  open: boolean;
  onClose: () => void;
}) {
  const [draft, setDraft] = useState(search.narrowing);
  const [opened, setOpened] = useState(false);
  if (open !== opened) {
    setOpened(open);
    if (open) setDraft(search.narrowing);
  }
  const count = useResultCount(open, draft, search.countWith);
  const modrinth = search.site === "modrinth";
  const modpacks = search.kind === "modpack";
  const drafted = activeFilters(
    filtersFor(draft, null, search.site, search.kind),
  );
  const target = search.target ? ` for ${targetLabel(search.target)}` : "";
  const versions = [
    { id: ANY, label: "Any" },
    ...(search.minecraftVersions ?? []).map((id) => ({ id, label: id })),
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
        <DialogTop stacked className="gap-1">
          <DialogTitle className="text-base">Filters</DialogTitle>
          <DialogDescription className="text-[13px]">
            {KIND_NAMES[search.kind]} on {SITE_LABELS[search.site]}
            {target}
          </DialogDescription>
        </DialogTop>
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
              {search.kind === "mod" && (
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
            <Categories search={search} draft={draft} onToggle={toggle} />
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
              search.narrow(draft);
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
                  <span>({resultCount(count.total, search.site)})</span>
                )}
              </>
            )}
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
