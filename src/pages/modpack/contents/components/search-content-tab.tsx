import { t } from "@lingui/core/macro";
import { Button, cn, TabsList, Spinner } from "@createrington/ui";
import { Muted } from "@/components/ui/muted";
import { SearchField } from "@/components/ui/search-field";
import { SegmentTab, Tabs } from "@/components/ui/tabs";
import {
  isBusyWith,
  type AddContent,
} from "@/pages/modpack/contents/hooks/use-add-content";
import {
  kindsSearchLabel,
  projectKey,
  SITE_LABELS,
  targetLabel,
  type ContentHit,
  type ContentSite,
} from "@/lib/contents";
import { SiteDot } from "@/components/content-tiles";
import { Installed, Installing } from "@/components/install-status";
import { PagingFooter } from "@/components/paging-footer";
import { HitRow } from "@/components/site-search/project-row";
import {
  FiltersButton,
  SortMenu,
} from "@/components/site-search/search-filters";
import { SearchResults } from "@/components/site-search/search-results";

const LOADING_ROWS = 8;

type RowState = "install" | "planning" | "installing" | "pack" | "installed";

function RowAction({
  hit,
  state,
  blocked,
  onInstall,
}: {
  hit: ContentHit;
  state: RowState;
  blocked: boolean;
  onInstall: (hit: ContentHit) => void;
}) {
  const name = hit.name;
  switch (state) {
    case "pack":
      return <Muted>{t`In modpack`}</Muted>;
    case "installed":
      return <Installed>{t`Installed`}</Installed>;
    case "installing":
      return <Installing />;
    case "planning":
    case "install":
      return (
        <Button
          variant="outline"
          size="sm"
          aria-label={t`Install ${name}`}
          disabled={blocked || state === "planning"}
          onClick={() => onInstall(hit)}
        >
          {state === "planning" && <Spinner />}
          {t`Install`}
        </Button>
      );
  }
}

export function SearchContentTab({
  add,
  sites,
  unavailable,
  rowBlocked,
  onOpen,
  onOpenSettings,
}: {
  add: AddContent;
  sites: ContentSite[];
  unavailable: boolean;
  rowBlocked: boolean;
  onOpen: (hit: ContentHit) => void;
  onOpenSettings: () => void;
}) {
  const stateOf = (hit: ContentHit): RowState => {
    const key = projectKey(hit);
    const working = isBusyWith(add.step, key) ? add.step.kind : null;
    if (working === "installing") return "installing";
    if (add.installedNow.has(key)) return "installed";
    if (hit.installed) return hit.installed.custom ? "installed" : "pack";
    if (working === "planning") return "planning";
    return "install";
  };
  const searchLabel = kindsSearchLabel(add.kind);
  const target = add.results ? targetLabel(add.results.target) : null;

  return (
    <>
      <div className="flex shrink-0 items-center gap-3 px-5 py-3">
        {sites.length > 1 && (
          <Tabs
            value={add.site}
            className="contents"
            onValueChange={add.setSite}
          >
            <TabsList aria-label={t`Site`} className="h-8 p-0.5">
              {sites.map((id) => (
                <SegmentTab key={id} value={id}>
                  <SiteDot site={id} />
                  {SITE_LABELS[id]}
                </SegmentTab>
              ))}
            </TabsList>
          </Tabs>
        )}
        <SearchField
          autoFocus
          value={add.text}
          label={searchLabel}
          placeholder={searchLabel}
          className="min-w-0 flex-1"
          disabled={unavailable}
          onChange={add.setText}
          onSubmit={add.submit}
        />
        <div
          className={cn("flex items-center gap-3", unavailable && "invisible")}
        >
          <SortMenu search={add} />
          <FiltersButton search={add} />
        </div>
      </div>
      <SearchResults
        search={add}
        loadingRows={LOADING_ROWS}
        unavailable={unavailable}
        onOpenSettings={onOpenSettings}
      >
        {(hit) => (
          <HitRow
            key={projectKey(hit)}
            hit={hit}
            action={
              <RowAction
                hit={hit}
                state={stateOf(hit)}
                blocked={rowBlocked || add.loading}
                onInstall={add.install}
              />
            }
            onOpen={() => onOpen(hit)}
          />
        )}
      </SearchResults>
      <PagingFooter
        note={target === null ? "" : t`For ${target}`}
        page={add.page}
        pages={add.results?.pagination.totalPages ?? null}
        disabled={add.loading}
        onGoTo={add.goTo}
      />
    </>
  );
}
