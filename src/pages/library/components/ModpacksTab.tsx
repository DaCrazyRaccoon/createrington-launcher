import { useEffect, useRef } from "react";
import { Button, cn, Tabs, TabsList } from "@createrington/ui";
import { ChevronLeft, ChevronRight, Download } from "lucide-react";
import type { Membership } from "@/lib/auth";
import {
  offeredSites,
  type ContentPreferences,
  type ContentSite,
} from "@/lib/settings";
import { formatCount, projectKey, SITE_LABELS } from "@/lib/contents";
import type { PackHit } from "@/lib/modpacks";
import type { FeaturedPack } from "@/lib/packs";
import { SiteDot } from "@/components/content-tiles";
import { CurseforgeUnavailable } from "@/components/curseforge-unavailable";
import { DialogBottom as Footer } from "@/components/ui/dialog";
import { EmptyState } from "@/components/ui/empty-state";
import { Notice } from "@/components/ui/notice";
import { SearchField } from "@/components/ui/search-field";
import { SegmentTab } from "@/components/ui/tabs";
import {
  FiltersButton,
  SortMenu,
} from "@/pages/modpack/contents/components/SearchFilters";
import { FeaturedRows } from "@/pages/library/components/FeaturedRows";
import {
  InLibrary,
  Installing,
  LoadingRows,
  PackRow,
} from "@/pages/library/components/PackRow";
import type { FeaturedEntry } from "@/pages/library/hooks/use-library";
import type {
  AddInstance,
  PackSite,
} from "@/pages/library/hooks/use-add-instance";

export interface FeaturedFailure {
  slug: string;
  message: string;
}

const SITES: { id: PackSite; label: string }[] = [
  { id: "curseforge", label: SITE_LABELS.curseforge },
  { id: "modrinth", label: SITE_LABELS.modrinth },
  { id: "createrington", label: "Createrington" },
];

const NOTE =
  "NeoForge, Forge, Fabric and Quilt modpacks, Minecraft 1.19 and newer";

function siteLabel(site: PackSite): string {
  return SITES.find((known) => known.id === site)?.label ?? "";
}

function PackSiteDot({ site }: { site: PackSite }) {
  if (site === "createrington") {
    return (
      <span
        aria-hidden="true"
        className="bg-primary size-2 shrink-0 rounded-full"
      />
    );
  }
  return <SiteDot site={site} />;
}

export function ModpacksTab({
  add,
  content,
  blockedSite,
  featured,
  featuredFailed,
  membership,
  noCurseforge,
  creating,
  failed,
  onInstallPack,
  onOpen,
  onOpenSettings,
}: {
  add: AddInstance;
  content: ContentPreferences;
  blockedSite: ContentSite | null;
  featured: FeaturedEntry[] | null;
  featuredFailed: boolean;
  membership: Membership;
  noCurseforge: boolean;
  creating: string | null;
  failed: FeaturedFailure | null;
  onInstallPack: (pack: FeaturedPack) => void;
  onOpen: (hit: PackHit) => void;
  onOpenSettings: () => void;
}) {
  const list = useRef<HTMLDivElement>(null);
  const resultsKey = add.resultsKey;
  const offered = offeredSites(content, blockedSite);
  const sites = SITES.filter((site) =>
    site.id === "createrington"
      ? content.createrington
      : offered.includes(site.id),
  );

  useEffect(() => {
    list.current?.scrollTo({ top: 0 });
  }, [resultsKey]);

  const unavailable = noCurseforge && add.packSite === "curseforge";
  const searching = add.packSite !== "createrington" && !unavailable;
  const pagination = add.results?.pagination ?? null;
  const isFirst = add.page === 0;
  const isLast =
    !searching || pagination === null || add.page >= pagination.totalPages - 1;
  const label = siteLabel(add.packSite);

  return (
    <>
      <div className="flex shrink-0 items-center gap-3 px-5 pt-3">
        {sites.length > 1 && (
          <Tabs
            value={add.packSite}
            className="contents"
            onValueChange={(next) => add.setPackSite(next as PackSite)}
          >
            <TabsList aria-label="Site" className="h-8 p-0.5">
              {sites.map((site) => (
                <SegmentTab key={site.id} value={site.id}>
                  <PackSiteDot site={site.id} />
                  {site.label}
                </SegmentTab>
              ))}
            </TabsList>
          </Tabs>
        )}
        <div className="flex-1" />
        <div
          className={cn("flex items-center gap-3", !searching && "invisible")}
        >
          <SortMenu add={add} />
          <FiltersButton add={add} />
        </div>
      </div>
      <div className="shrink-0 px-5 py-3">
        <SearchField
          autoFocus
          value={add.text}
          label={`Search modpacks on ${label}`}
          placeholder={`Search modpacks on ${label}`}
          disabled={unavailable}
          onChange={add.setText}
          onSubmit={add.submit}
        />
      </div>
      <div
        ref={list}
        className="border-border min-h-0 flex-1 overflow-y-auto border-t"
      >
        {unavailable ? (
          <div className="flex justify-center px-4 py-8">
            <CurseforgeUnavailable onOpenSettings={onOpenSettings} />
          </div>
        ) : !searching ? (
          <FeaturedRows
            featured={featured}
            failed={featuredFailed}
            membership={membership}
            search={add.text}
            creating={creating}
            failure={failed}
            onInstall={onInstallPack}
          />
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
            {add.results.projects.map((hit) => {
              const key = projectKey(hit);
              const failure =
                add.installFailure?.key === key ? add.installFailure : null;
              return (
                <PackRow
                  key={key}
                  iconUrl={hit.iconUrl}
                  name={hit.name}
                  author={hit.author}
                  summary={
                    failure ? (
                      <span className="text-destructive">
                        {failure.message}
                      </span>
                    ) : (
                      hit.summary
                    )
                  }
                  middle={
                    <>
                      <Download className="size-3.5 shrink-0" />
                      {formatCount(hit.downloads)}
                    </>
                  }
                  action={
                    add.installing === key ? (
                      <Installing />
                    ) : hit.instance ? (
                      <InLibrary />
                    ) : (
                      <Button
                        variant="outline"
                        size="sm"
                        aria-label={`Install ${hit.name}`}
                        disabled={add.installing !== null || add.loading}
                        onClick={() => add.install(hit)}
                      >
                        Install
                      </Button>
                    )
                  }
                  onOpen={() => onOpen(hit)}
                />
              );
            })}
          </div>
        )}
      </div>
      <Footer>
        <p className="text-muted-foreground mr-auto text-xs">
          {searching ? NOTE : ""}
        </p>
        <Button
          variant="ghost"
          size="sm"
          disabled={isFirst || !searching || add.loading}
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
