import { t } from "@lingui/core/macro";
import { useState, type ReactNode } from "react";
import { Button, Skeleton } from "@createrington/ui";
import { FolderOpen } from "lucide-react";
import type { Screenshots } from "@/pages/modpack/screenshots/hooks/use-screenshots";
import { useToday } from "@/hooks/use-today";
import { dateOf, type ScreenshotRow } from "@/lib/screenshots";
import { whenInSentence, whenLabel } from "@/lib/format";
import { DataTableScroller } from "@/components/ui/data-table";
import { EmptyState, ErrorState } from "@/components/ui/empty-state";
import { PagePanel } from "@/components/ui/page-panel";
import { PictureTile } from "@/components/ui/picture-tile";
import {
  TileGrid,
  TileGridSkeleton,
  TilePicture,
} from "@/components/ui/tile-grid";
import { TitledPage } from "@/components/page-frame";
import { ScreenshotViewer } from "@/pages/modpack/screenshots/components/screenshot-viewer";

interface ScreenshotsPageProps {
  instance: string;
  screenshots: Screenshots;
  notice: ReactNode;
}

interface Viewing {
  name: string;
  index: number;
}

const LOADING_TILES = 6;

function nameOf(screenshot: ScreenshotRow) {
  return screenshot.name;
}

function Tile({
  screenshot,
  label,
  when,
  onOpen,
}: {
  screenshot: ScreenshotRow;
  label: string;
  when: string;
  onOpen: () => void;
}) {
  return (
    <PictureTile
      label={t`Screenshot from ${when}`}
      caption={label}
      picture={
        <TilePicture
          src={screenshot.thumbnailUrl}
          costly={!screenshot.thumbnailMade}
        />
      }
      onClick={onOpen}
    />
  );
}

function shownIndex(
  viewing: Viewing | null,
  rows: ScreenshotRow[] | null,
): number | null {
  if (viewing === null || rows === null || rows.length === 0) return null;
  const found = rows.findIndex((row) => row.name === viewing.name);
  return found >= 0 ? found : Math.min(viewing.index, rows.length - 1);
}

function LoadingTile() {
  return (
    <div className="flex flex-col gap-1.5">
      <Skeleton className="aspect-video w-full rounded-md" />
      <div className="flex h-4 items-center">
        <Skeleton className="h-3 w-24" />
      </div>
    </div>
  );
}

export function ScreenshotsPage({
  instance,
  screenshots,
  notice,
}: ScreenshotsPageProps) {
  const [viewing, setViewing] = useState<Viewing | null>(null);
  const [scroller, setScroller] = useState<HTMLDivElement | null>(null);
  const today = useToday();
  const now = new Date(today);
  const rows = screenshots.rows;
  const shown = shownIndex(viewing, rows);
  const labelOf = (screenshot: ScreenshotRow) =>
    whenLabel(dateOf(screenshot), now);
  const whenOf = (screenshot: ScreenshotRow) =>
    whenInSentence(dateOf(screenshot), now);
  const view = (index: number) => {
    if (rows?.[index]) setViewing({ name: rows[index].name, index });
  };

  return (
    <>
      <TitledPage
        header={
          <>
            <h1 className="text-base font-semibold">{t`Screenshots`}</h1>
            <div className="flex-1" />
            <Button
              variant="outline"
              size="sm"
              aria-label={t`Open the screenshots folder`}
              onClick={screenshots.openFolder}
            >
              <FolderOpen />
              {t({
                message: "Files",
                comment: "Button: opens the screenshots folder",
              })}
            </Button>
          </>
        }
        notice={notice}
      >
        <PagePanel label={t`Screenshots`}>
          <DataTableScroller ref={setScroller}>
            {screenshots.failed ? (
              <ErrorState error={screenshots.error} onRetry={screenshots.retry}>
                {t`Could not load the screenshots.`}
              </ErrorState>
            ) : rows === null ? (
              <TileGridSkeleton>
                {Array.from({ length: LOADING_TILES }, (_, index) => (
                  <LoadingTile key={index} />
                ))}
              </TileGridSkeleton>
            ) : rows.length === 0 ? (
              <EmptyState title={t`No screenshots yet`}>
                {t`Press F2 in the game to take one.`}
              </EmptyState>
            ) : (
              <TileGrid scroller={scroller} items={rows} itemKey={nameOf}>
                {(screenshot, index) => (
                  <Tile
                    screenshot={screenshot}
                    label={labelOf(screenshot)}
                    when={whenOf(screenshot)}
                    onOpen={() => view(index)}
                  />
                )}
              </TileGrid>
            )}
          </DataTableScroller>
        </PagePanel>
      </TitledPage>
      {shown !== null && rows !== null && (
        <ScreenshotViewer
          key={instance}
          screenshot={rows[shown]}
          label={labelOf(rows[shown])}
          when={whenOf(rows[shown])}
          position={shown + 1}
          count={rows.length}
          onStep={view}
          onClose={() => setViewing(null)}
          onCopy={() => screenshots.copy(rows[shown].name)}
          onDelete={() => screenshots.remove(rows[shown].name)}
          onReveal={() => screenshots.reveal(rows[shown].name)}
        />
      )}
    </>
  );
}
