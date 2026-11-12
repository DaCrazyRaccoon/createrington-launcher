import { useEffect, useRef } from "react";
import { Button, cn, Skeleton, Tabs, TabsList } from "@createrington/ui";
import { DialogBottom as Footer } from "@/components/ui/dialog";
import { Muted } from "@/components/ui/muted";
import { EmptyState } from "@/components/ui/empty-state";
import { ListRow } from "@/components/ui/list-row";
import { SearchField } from "@/components/ui/search-field";
import { SegmentTab } from "@/components/ui/tabs";
import {
  Check,
  ChevronLeft,
  ChevronRight,
  Download,
  LoaderCircle,
} from "lucide-react";
import type { AddContent } from "@/pages/modpack/contents/hooks/use-add-content";
import {
  formatCount,
  projectKey,
  SITE_LABELS,
  targetLabel,
  type ContentHit,
  type ContentSite,
} from "@/lib/contents";
import { ContentIcon, SiteDot } from "@/components/content-tiles";
import { CurseforgeUnavailable } from "@/components/curseforge-unavailable";
import { Notice } from "@/components/ui/notice";
import {
  FiltersButton,
  SortMenu,
} from "@/pages/modpack/contents/components/SearchFilters";

const LOADING_ROWS = 8;
const ROW = "grid-cols-[minmax(0,1fr)_5.5rem_8.5rem]";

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
      return (
        <Muted>
          <Check className="text-success size-3.5" />
          Installed
        </Muted>
      );
    case "installing":
      return (
        <Muted>
          <LoaderCircle className="size-3.5 animate-spin" />
          Installing
        </Muted>
      );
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

function HitRow({
  hit,
  state,
  blocked,
  onInstall,
  onOpen,
}: {
  hit: ContentHit;
  state: RowState;
  blocked: boolean;
  onInstall: (hit: ContentHit) => void;
  onOpen: (hit: ContentHit) => void;
}) {
  return (
    <ListRow
      label={`Open the detail of ${hit.name}`}
      className={ROW}
      onOpen={() => onOpen(hit)}
    >
      <div className="flex min-w-0 items-center gap-3 pr-3 pl-5">
        <ContentIcon
          key={hit.iconUrl ?? ""}
          sources={[hit.iconUrl]}
          className="size-9"
        />
        <div className="flex min-w-0 flex-col">
          <span className="flex min-w-0 items-center gap-2 leading-[18px]">
            <span className="truncate font-medium">{hit.name}</span>
            {hit.author && (
              <span className="text-muted-foreground shrink-0 text-xs">
                {hit.author}
              </span>
            )}
          </span>
          <span className="text-muted-foreground h-4 truncate text-xs leading-4">
            {hit.summary}
          </span>
        </div>
      </div>
      <div className="text-muted-foreground flex items-center justify-end gap-1 pr-3 text-[13px] tabular-nums">
        <Download className="size-3.5 shrink-0" />
        {formatCount(hit.downloads)}
      </div>
      <div className="flex justify-end pr-5">
        <RowAction
          hit={hit}
          state={state}
          blocked={blocked}
          onInstall={onInstall}
        />
      </div>
    </ListRow>
  );
}

function LoadingRows() {
  return (
    <div aria-busy="true">
      {Array.from({ length: LOADING_ROWS }, (_, index) => (
        <ListRow key={index} className={ROW}>
          <div className="flex items-center gap-3 pr-3 pl-5">
            <Skeleton className="size-9 rounded-md" />
            <div className="flex flex-col gap-1.5">
              <Skeleton className="h-3.5 w-40" />
              <Skeleton className="h-3 w-64" />
            </div>
          </div>
          <div className="flex justify-end pr-3">
            <Skeleton className="h-3.5 w-10" />
          </div>
          <div className="flex justify-end pr-5">
            <Skeleton className="h-8 w-17" />
          </div>
        </ListRow>
      ))}
    </div>
  );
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
  const list = useRef<HTMLDivElement>(null);
  const resultsKey = add.resultsKey;

  useEffect(() => {
    list.current?.scrollTo({ top: 0 });
  }, [resultsKey]);

  const pagination = add.results?.pagination ?? null;
  const isFirst = add.page === 0;
  const isLast = pagination === null || add.page >= pagination.totalPages - 1;

  const stateOf = (hit: ContentHit): RowState => {
    const key = projectKey(hit);
    if (add.installing === key) return "installing";
    if (add.installedNow.has(key)) return "installed";
    if (hit.installed) return hit.installed.custom ? "installed" : "pack";
    if (add.planning === key) return "planning";
    return "install";
  };

  const footerText = add.results
    ? `For ${targetLabel(add.results.target)}`
    : "";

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
          <SortMenu add={add} />
          <FiltersButton add={add} />
        </div>
      </div>
      <div
        ref={list}
        className="border-border min-h-0 flex-1 overflow-y-auto border-t"
      >
        {unavailable ? (
          <div className="flex justify-center px-4 py-8">
            <CurseforgeUnavailable onOpenSettings={onOpenSettings} />
          </div>
        ) : add.failure ? (
          <div className="flex h-full items-center justify-center p-6">
            <Notice title={add.failure}>
              <Button variant="outline" size="sm" onClick={add.dismissFailure}>
                Dismiss
              </Button>
            </Notice>
          </div>
        ) : add.results === null ? (
          <LoadingRows />
        ) : add.results.projects.length === 0 ? (
          <EmptyState>Nothing matches.</EmptyState>
        ) : (
          <div className={cn(add.loading && "opacity-60")}>
            {add.results.projects.map((hit) => (
              <HitRow
                key={projectKey(hit)}
                hit={hit}
                state={stateOf(hit)}
                blocked={rowBlocked || add.loading}
                onInstall={add.install}
                onOpen={onOpen}
              />
            ))}
          </div>
        )}
      </div>
      <Footer>
        <p className="text-muted-foreground mr-auto text-xs">{footerText}</p>
        <Button
          variant="ghost"
          size="sm"
          disabled={isFirst || add.loading}
          onClick={() => add.goTo(add.page - 1)}
        >
          <ChevronLeft />
          Previous
        </Button>
        <Button
          variant="ghost"
          size="sm"
          disabled={isLast || add.loading}
          onClick={() => add.goTo(add.page + 1)}
        >
          Next
          <ChevronRight />
        </Button>
      </Footer>
    </>
  );
}
