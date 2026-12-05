import { useEffect, useRef, type ReactNode } from "react";
import { t } from "@lingui/core/macro";
import { Button, cn } from "@createrington/ui";
import type { SiteSearch } from "@/hooks/use-site-search";
import { CurseforgeUnavailable } from "@/components/curseforge-unavailable";
import { LoadingRows } from "@/components/site-search/project-row";
import { EmptyState } from "@/components/ui/empty-state";
import { Notice } from "@/components/ui/notice";

interface Listed<Hit> {
  projects: Hit[];
}

export function SearchResults<Hit>({
  search,
  loadingRows,
  wide,
  unavailable,
  onOpenSettings,
  children,
}: {
  search: Pick<
    SiteSearch<Listed<Hit>>,
    "results" | "resultsKey" | "loading" | "failure" | "dismissFailure"
  >;
  loadingRows: number;
  wide?: boolean;
  unavailable: boolean;
  onOpenSettings: () => void;
  children: (hit: Hit) => ReactNode;
}) {
  const list = useRef<HTMLDivElement>(null);
  const resultsKey = search.resultsKey;

  useEffect(() => {
    list.current?.scrollTo({ top: 0 });
  }, [resultsKey]);

  return (
    <div
      ref={list}
      className="border-border min-h-0 flex-1 overflow-y-auto border-t"
    >
      {unavailable ? (
        <div className="flex justify-center px-4 py-8">
          <CurseforgeUnavailable onOpenSettings={onOpenSettings} />
        </div>
      ) : search.failure ? (
        <div className="flex h-full items-center justify-center p-6">
          <Notice title={search.failure}>
            <Button variant="outline" size="sm" onClick={search.dismissFailure}>
              {t`Dismiss`}
            </Button>
          </Notice>
        </div>
      ) : search.results === null ? (
        <LoadingRows rows={loadingRows} wide={wide} />
      ) : search.results.projects.length === 0 ? (
        <EmptyState>{t`No results`}</EmptyState>
      ) : (
        <div className={cn(search.loading && "opacity-60")}>
          {search.results.projects.map(children)}
        </div>
      )}
    </div>
  );
}
