import { useState, type ReactNode } from "react";
import { Button, Skeleton } from "@createrington/ui";
import { FolderOpen } from "lucide-react";
import type { Screenshots } from "@/pages/modpack/screenshots/hooks/use-screenshots";
import { useToday } from "@/hooks/use-today";
import { takenAt, type ScreenshotRow } from "@/lib/screenshots";
import { tileColumns } from "@/lib/trackWidths";
import { whenLabel } from "@/lib/when";
import { DataTableScroller } from "@/components/ui/data-table";
import { StillImage } from "@/components/ui/still-image";
import { TitledPage } from "@/components/page-frame";
import { ScreenshotViewer } from "@/pages/modpack/screenshots/components/ScreenshotViewer";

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
const GRID = "grid gap-x-3 gap-y-4 px-6 pt-4 pb-5";
const TILE_COLUMNS = tileColumns(240);

function Tile({
  screenshot,
  label,
  onOpen,
}: {
  screenshot: ScreenshotRow;
  label: string;
  onOpen: () => void;
}) {
  return (
    <button
      type="button"
      aria-label={`Screenshot from ${label}`}
      className="group flex w-full min-w-0 flex-col gap-1.5 text-left"
      onClick={onOpen}
    >
      <span className="bg-background relative block aspect-video w-full overflow-hidden rounded-md outline-2 -outline-offset-2 outline-transparent ring-1 ring-white/8 transition-[outline-color] group-hover:outline-white/35 group-focus-visible:outline-white/35">
        <StillImage
          src={screenshot.thumbnailUrl}
          alt=""
          draggable={false}
          loading="lazy"
          className="absolute inset-0 size-full object-cover"
        />
      </span>
      <span className="text-muted-foreground group-hover:text-foreground text-xs tabular-nums transition-colors">
        {label}
      </span>
    </button>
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
  const today = useToday();
  const now = new Date(today);
  const rows = screenshots.rows;
  const loading = rows === null && !screenshots.failed;
  const shown = shownIndex(viewing, rows);
  const labelOf = (screenshot: ScreenshotRow) =>
    whenLabel(takenAt(screenshot), now);
  const view = (index: number) => {
    if (rows?.[index]) setViewing({ name: rows[index].name, index });
  };

  return (
    <>
      <TitledPage
        header={
          <>
            <h1 className="text-base font-semibold">Screenshots</h1>
            <div className="flex-1" />
            <Button
              variant="outline"
              size="sm"
              aria-label="Open the screenshots folder"
              onClick={screenshots.openFolder}
            >
              <FolderOpen />
              Files
            </Button>
          </>
        }
        notice={notice}
      >
        <section
          aria-label="Screenshots"
          className="relative flex min-h-0 flex-1"
        >
          <div className="bg-card border-border flex min-w-0 flex-1 flex-col overflow-hidden border-t">
            <DataTableScroller>
              {screenshots.failed ? (
                <div className="text-destructive flex flex-col items-center gap-3 px-4 py-8 text-center">
                  <p>The screenshots could not be read.</p>
                  <Button
                    variant="outline"
                    size="sm"
                    className="mb-1"
                    onClick={screenshots.retry}
                  >
                    Try again
                  </Button>
                </div>
              ) : loading ? (
                <div className={GRID} style={TILE_COLUMNS}>
                  {Array.from({ length: LOADING_TILES }, (_, index) => (
                    <LoadingTile key={index} />
                  ))}
                </div>
              ) : rows !== null && rows.length === 0 ? (
                <div className="text-muted-foreground flex flex-col items-center gap-1 px-4 py-8 text-center">
                  <p className="text-foreground font-medium">
                    No screenshots yet
                  </p>
                  <p>
                    Press F2 in the game to take one. It shows up here the next
                    time you open this page.
                  </p>
                </div>
              ) : (
                <ul className={GRID} style={TILE_COLUMNS}>
                  {rows?.map((screenshot, index) => (
                    <li key={screenshot.name} className="min-w-0">
                      <Tile
                        screenshot={screenshot}
                        label={labelOf(screenshot)}
                        onOpen={() => view(index)}
                      />
                    </li>
                  ))}
                </ul>
              )}
            </DataTableScroller>
          </div>
        </section>
      </TitledPage>
      {shown !== null && rows !== null && (
        <ScreenshotViewer
          key={instance}
          screenshot={rows[shown]}
          label={labelOf(rows[shown])}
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
