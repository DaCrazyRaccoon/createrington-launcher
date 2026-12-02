import { useState } from "react";
import { plural, t } from "@lingui/core/macro";
import { Trans } from "@lingui/react/macro";
import {
  Button,
  Checkbox,
  cn,
  Dialog,
  DialogDescription,
  DialogTitle,
  Switch,
  Spinner,
} from "@createrington/ui";
import type { Narrowable } from "@/hooks/use-site-search";
import { useResultCount } from "@/components/site-search/use-result-count";
import { LOADER_KINDS, LOADER_NAMES } from "@/lib/loaders";
import {
  activeFilters,
  categoryGroups,
  filtersFor,
  kindsOnSiteLabel,
  NO_NARROWING,
  resultCount,
  SITE_LABELS,
  targetLabel,
  type ContentAge,
  type ContentEnvironment,
  type Narrowing,
} from "@/lib/contents";
import { keepOpenOnTitleBar } from "@/lib/title-bar";
import { DialogBottom, DialogContent, DialogTop } from "@/components/ui/dialog";
import { RowLabel } from "@/components/ui/row";
import { Choice } from "@/components/filter-fields";

const ANY = "any";

function environmentChoices(): {
  id: ContentEnvironment | typeof ANY;
  label: string;
}[] {
  return [
    { id: ANY, label: t({ message: "Any", context: "Environment" }) },
    {
      id: "client",
      label: t({ message: "Client", comment: "Where a mod runs" }),
    },
    {
      id: "server",
      label: t({ message: "Server", comment: "Where a mod runs" }),
    },
  ];
}

function ageChoices(): { id: ContentAge | typeof ANY; label: string }[] {
  return [
    { id: ANY, label: t`Any time` },
    { id: "week", label: t`Past week` },
    { id: "month", label: t`Past month` },
    { id: "quarter", label: t`Past 3 months` },
    { id: "year", label: t`Past year` },
  ];
}

function licenseChoices(): { id: string; label: string }[] {
  return [
    { id: ANY, label: t`Any license` },
    { id: "MIT", label: "MIT" },
    { id: "Apache-2.0", label: "Apache 2.0" },
    { id: "GPL-3.0-only", label: "GPL 3.0" },
    { id: "GPL-3.0-or-later", label: t`GPL 3.0 or later` },
    { id: "LGPL-3.0-only", label: "LGPL 3.0" },
    { id: "LGPL-3.0-or-later", label: t`LGPL 3.0 or later` },
    { id: "MPL-2.0", label: "MPL 2.0" },
    { id: "CC0-1.0", label: "CC0 1.0" },
    { id: "LicenseRef-All-Rights-Reserved", label: t`All rights reserved` },
  ];
}

function packLoaderChoices(): { id: string; label: string }[] {
  return [
    { id: ANY, label: t({ message: "Any", context: "Loader" }) },
    ...LOADER_KINDS.map((kind) => ({ id: kind, label: LOADER_NAMES[kind] })),
  ];
}

function Categories({
  search,
  draft,
  most,
  onToggle,
}: {
  search: Narrowable;
  draft: Narrowing;
  most: number;
  onToggle: (id: string) => void;
}) {
  if (search.categoriesFailed || !search.categoryList) {
    return (
      <p className="text-muted-foreground text-[13px]">
        {search.categoriesFailed
          ? t`Could not load the categories.`
          : t`Loading categories`}
      </p>
    );
  }
  const full = draft.categories.length >= most;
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
  const offered = search.offered;
  const most = offered?.mostCategories ?? 0;
  const byPack =
    offered !== null && (offered.loader || offered.minecraftVersion);
  const byProject =
    offered !== null &&
    (offered.environment ||
      offered.updatedWithin ||
      offered.license ||
      offered.openSource);
  const drafted = activeFilters(filtersFor(draft, null));
  const site = SITE_LABELS[search.site];
  const target = search.target && targetLabel(search.target);
  const picked = draft.categories.length;
  const total =
    count.total === null
      ? null
      : resultCount(count.total, offered?.mostResults ?? null);
  const versions = [
    { id: ANY, label: t({ message: "Any", context: "Minecraft version" }) },
    ...(search.minecraftVersions ?? []).map((id) => ({ id, label: id })),
  ];
  const edit = (patch: Partial<Narrowing>) =>
    setDraft((now) => ({ ...now, ...patch }));
  const toggle = (id: string) =>
    setDraft((now) => ({
      ...now,
      categories: now.categories.includes(id)
        ? now.categories.filter((picked) => picked !== id)
        : now.categories.length < most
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
          <DialogTitle className="text-base">{t`Filters`}</DialogTitle>
          <DialogDescription className="text-[13px]">
            {kindsOnSiteLabel(search.kind, site, target)}
          </DialogDescription>
        </DialogTop>
        <div className="flex min-h-0 flex-col gap-5 overflow-y-auto px-5 pt-4 pb-5">
          {byPack && (
            <div className="grid grid-cols-2 gap-x-6 gap-y-4">
              {offered.loader && (
                <Choice
                  label={t`Loader`}
                  value={draft.loader ?? ANY}
                  options={packLoaderChoices()}
                  onChange={(next) =>
                    edit({ loader: next === ANY ? null : next })
                  }
                />
              )}
              {offered.minecraftVersion && (
                <Choice
                  label={t`Minecraft version`}
                  value={draft.minecraftVersion ?? ANY}
                  options={versions}
                  onChange={(next) =>
                    edit({ minecraftVersion: next === ANY ? null : next })
                  }
                />
              )}
            </div>
          )}
          {byProject && (
            <div className="grid grid-cols-2 gap-x-6 gap-y-4">
              {offered.environment && (
                <Choice
                  label={t`Environment`}
                  value={draft.environment ?? ANY}
                  options={environmentChoices()}
                  onChange={(next) =>
                    edit({ environment: next === ANY ? null : next })
                  }
                />
              )}
              {offered.updatedWithin && (
                <Choice
                  label={t`Updated within`}
                  value={draft.updatedWithin ?? ANY}
                  options={ageChoices()}
                  onChange={(next) =>
                    edit({ updatedWithin: next === ANY ? null : next })
                  }
                />
              )}
              {offered.license && (
                <Choice
                  label={t`License`}
                  value={draft.license ?? ANY}
                  options={licenseChoices()}
                  onChange={(next) =>
                    edit({ license: next === ANY ? null : next })
                  }
                />
              )}
              {offered.openSource && (
                <label className="flex h-8 cursor-pointer items-center gap-2.5 self-end text-[13px]">
                  <Switch
                    checked={draft.openSource}
                    onCheckedChange={(on) => edit({ openSource: on })}
                  />
                  {t`Open source only`}
                </label>
              )}
            </div>
          )}
          <div className="flex flex-col gap-2">
            <div className="flex items-baseline justify-between">
              <span className="text-[13px] font-medium">{t`Categories`}</span>
              <span className="text-muted-foreground text-xs tabular-nums">
                {plural(picked, {
                  one: `# of ${most} selected`,
                  other: `# of ${most} selected`,
                })}
              </span>
            </div>
            <Categories
              search={search}
              draft={draft}
              most={most}
              onToggle={toggle}
            />
          </div>
        </div>
        <DialogBottom>
          <Button
            variant="ghost"
            size="sm"
            className="mr-auto"
            disabled={drafted === 0}
            onClick={() => setDraft(NO_NARROWING)}
          >
            {t`Clear all`}
          </Button>
          <Button variant="outline" size="sm" onClick={onClose}>
            {t`Cancel`}
          </Button>
          <Button
            size="sm"
            className="w-44 tabular-nums"
            disabled={count.loading}
            onClick={() => {
              search.narrow(draft);
              onClose();
            }}
          >
            {count.loading ? (
              <Spinner aria-hidden={false} aria-label={t`Counting results`} />
            ) : total === null ? (
              t`Apply`
            ) : (
              <Trans>
                Apply <span>({total})</span>
              </Trans>
            )}
          </Button>
        </DialogBottom>
      </DialogContent>
    </Dialog>
  );
}
