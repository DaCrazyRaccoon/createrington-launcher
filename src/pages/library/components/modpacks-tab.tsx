import { Button, cn, TabsList } from "@createrington/ui";
import { i18n } from "@lingui/core";
import { msg, t } from "@lingui/core/macro";
import type { Membership } from "@/lib/auth";
import {
  offeredSites,
  type ContentPreferences,
  type ContentSite,
} from "@/lib/settings";
import { projectKey, SITE_LABELS } from "@/lib/contents";
import type { PackHit } from "@/lib/modpacks";
import type { FeaturedPack } from "@/lib/packs";
import { SiteDot } from "@/components/content-tiles";
import { Installed, Installing } from "@/components/install-status";
import { PagingFooter } from "@/components/paging-footer";
import { HitRow } from "@/components/site-search/project-row";
import { SearchField } from "@/components/ui/search-field";
import { SegmentTab, Tabs } from "@/components/ui/tabs";
import {
  FiltersButton,
  SortMenu,
} from "@/components/site-search/search-filters";
import { SearchResults } from "@/components/site-search/search-results";
import {
  FeaturedRows,
  type FeaturedFailure,
} from "@/pages/library/components/featured-rows";
import type {
  AddInstance,
  PackSite,
} from "@/pages/library/hooks/use-add-instance";

const SITES: { id: PackSite; label: string }[] = [
  { id: "curseforge", label: SITE_LABELS.curseforge },
  { id: "modrinth", label: SITE_LABELS.modrinth },
  { id: "createrington", label: "Createrington" },
];

const LOADING_ROWS = 7;

const NOTE = msg`NeoForge, Forge, Fabric and Quilt modpacks, Minecraft 1.19 and newer`;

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
  featured: FeaturedPack[] | null;
  featuredFailed: boolean;
  membership: Membership;
  noCurseforge: boolean;
  creating: string | null;
  failed: FeaturedFailure | null;
  onInstallPack: (pack: FeaturedPack) => void;
  onOpen: (hit: PackHit) => void;
  onOpenSettings: () => void;
}) {
  const blockedSite: ContentSite | null = noCurseforge ? "curseforge" : null;
  const offered = offeredSites(content, blockedSite);
  const sites = SITES.filter((site) =>
    site.id === "createrington"
      ? content.createrington
      : offered.includes(site.id),
  );

  const unavailable = noCurseforge && add.packSite === "curseforge";
  const searching = add.packSite !== "createrington" && !unavailable;

  return (
    <>
      <div className="flex shrink-0 items-center gap-3 px-5 pt-3">
        {sites.length > 1 && (
          <Tabs
            value={add.packSite}
            className="contents"
            onValueChange={add.setPackSite}
          >
            <TabsList aria-label={t`Site`} className="h-8 p-0.5">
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
          <SortMenu search={add} />
          <FiltersButton search={add} />
        </div>
      </div>
      <div className="shrink-0 px-5 py-3">
        <SearchField
          autoFocus
          value={add.text}
          label={t`Search modpacks`}
          placeholder={t`Search modpacks`}
          disabled={unavailable}
          onChange={add.setText}
          onSubmit={add.submit}
        />
      </div>
      {add.packSite === "createrington" ? (
        <div className="border-border min-h-0 flex-1 overflow-y-auto border-t">
          <FeaturedRows
            featured={featured}
            failed={featuredFailed}
            membership={membership}
            search={add.text}
            creating={creating}
            failure={failed}
            onInstall={onInstallPack}
          />
        </div>
      ) : (
        <SearchResults
          search={add}
          loadingRows={LOADING_ROWS}
          wide
          unavailable={unavailable}
          onOpenSettings={onOpenSettings}
        >
          {(hit) => {
            const key = projectKey(hit);
            const name = hit.name;
            return (
              <HitRow
                key={key}
                hit={hit}
                failure={
                  add.installFailure?.key === key
                    ? add.installFailure.message
                    : null
                }
                action={
                  add.installing === key ? (
                    <Installing />
                  ) : hit.instance ? (
                    <Installed>{t`In library`}</Installed>
                  ) : (
                    <Button
                      variant="outline"
                      size="sm"
                      aria-label={t`Install ${name}`}
                      disabled={add.installing !== null || add.loading}
                      onClick={() => add.install(hit)}
                    >
                      {t({
                        message: "Install",
                        comment: "Button: installs the modpack",
                      })}
                    </Button>
                  )
                }
                wide
                onOpen={() => onOpen(hit)}
              />
            );
          }}
        </SearchResults>
      )}
      <PagingFooter
        note={searching ? i18n._(NOTE) : ""}
        page={add.page}
        pages={add.results?.pagination.totalPages ?? null}
        disabled={add.loading || !searching}
        onGoTo={add.goTo}
      />
    </>
  );
}
