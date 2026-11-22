import { Button, cn, Tabs, TabsList } from "@createrington/ui";
import { Muted } from "@/components/ui/muted";
import { SearchField } from "@/components/ui/search-field";
import { SegmentTab } from "@/components/ui/tabs";
import { LoaderCircle } from "lucide-react";
import {
  isBusyWith,
  type AddContent,
} from "@/pages/modpack/contents/hooks/use-add-content";
import {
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
  switch (state) {
    case "pack":
      return <Muted>In modpack</Muted>;
    case "installed":
      return <Installed>Installed</Installed>;
    case "installing":
      return <Installing />;
    case "planning":
    case "install":
      return (
        <Button
          variant="outline"
          size="sm"
          aria-label={`Install ${hit.name}`}
          disabled={blocked || state === "planning"}
          onClick={() => onInstall(hit)}
        >
          {state === "planning" && <LoaderCircle className="animate-spin" />}
          Install
        </Button>
      );
  }
}

export function SearchContentTab({
  add,
  sites,
  noun,
  unavailable,
  rowBlocked,
  onOpen,
  onOpenSettings,
}: {
  add: AddContent;
  sites: ContentSite[];
  noun: string;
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

  return (
    <>
      <div className="flex shrink-0 items-center gap-3 px-5 py-3">
        {sites.length > 1 && (
          <Tabs
            value={add.site}
            className="contents"
            onValueChange={(next) => add.setSite(next as ContentSite)}
          >
            <TabsList aria-label="Site" className="h-8 p-0.5">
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
          label={`Search ${noun} on ${SITE_LABELS[add.site]}`}
          placeholder={`Search ${noun} on ${SITE_LABELS[add.site]}`}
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
        note={add.results ? `For ${targetLabel(add.results.target)}` : ""}
        page={add.page}
        pages={add.results?.pagination.totalPages ?? null}
        disabled={add.loading}
        onGoTo={add.goTo}
      />
    </>
  );
}
