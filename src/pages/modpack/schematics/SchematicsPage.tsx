import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { Button, Skeleton } from "@createrington/ui";
import { DraftingCompass, FolderOpen, Plus } from "lucide-react";
import type { Schematics } from "@/pages/modpack/schematics/hooks/use-schematics";
import { nameMatches } from "@/lib/library";
import { sizeLine, type SchematicRow } from "@/lib/schematics";
import { tileColumns } from "@/lib/trackWidths";
import { DataTableScroller } from "@/components/ui/data-table";
import { EmptyState, ErrorState } from "@/components/ui/empty-state";
import { PagePanel } from "@/components/ui/page-panel";
import { SearchField } from "@/components/ui/search-field";
import { StillImage } from "@/components/ui/still-image";
import { TitledPage } from "@/components/page-frame";
import { SchematicViewer } from "@/pages/modpack/schematics/components/SchematicViewer";
import {
  thumbnailKey,
  thumbnailSeen,
  useSchematicThumbnails,
} from "@/pages/modpack/schematics/hooks/use-schematic-thumbnails";

interface SchematicsPageProps {
  instance: string;
  schematics: Schematics;
  notice: ReactNode;
  onOpenScreenshots?: () => void;
}

interface Viewing {
  file: string;
  index: number;
}

const LOADING_TILES = 6;
const GRID = "grid gap-x-3 gap-y-4 px-6 pt-4 pb-5";
const TILE_COLUMNS = tileColumns(240);
const DAMAGED = "Not a schematic the launcher can read";

function Tile({
  schematic,
  thumbnail,
  thumbnailKey: key,
  onBroken,
  onOpen,
}: {
  schematic: SchematicRow;
  thumbnail: string | null | undefined;
  thumbnailKey: string;
  onBroken: (key: string) => void;
  onOpen: () => void;
}) {
  const tile = useRef<HTMLButtonElement>(null);
  const waiting = thumbnail === undefined && !schematic.damaged;

  useEffect(() => {
    const element = tile.current;
    if (!waiting || !element) return;
    const watcher = new IntersectionObserver(([entry]) =>
      thumbnailSeen(key, entry.isIntersecting),
    );
    watcher.observe(element);
    return () => {
      watcher.disconnect();
      thumbnailSeen(key, false);
    };
  }, [waiting, key]);

  return (
    <button
      ref={tile}
      type="button"
      aria-label={`Open the schematic ${schematic.name}`}
      className="group flex w-full min-w-0 flex-col gap-1.5 text-left"
      disabled={schematic.damaged}
      onClick={onOpen}
    >
      <span className="bg-background relative block aspect-video w-full overflow-hidden rounded-md outline-2 -outline-offset-2 outline-transparent ring-edge ring-1 transition-[outline-color] group-hover:outline-foreground/35 group-focus-visible:outline-focus group-disabled:outline-transparent">
        {thumbnail ? (
          <StillImage
            src={thumbnail}
            alt=""
            draggable={false}
            className="absolute inset-0 size-full object-cover"
            onError={() => onBroken(key)}
          />
        ) : thumbnail === undefined && !schematic.damaged ? (
          <Skeleton className="absolute inset-0 rounded-none" />
        ) : (
          <span className="text-muted-foreground absolute inset-0 grid place-items-center">
            <DraftingCompass className="size-6" />
          </span>
        )}
      </span>
      <span className="flex min-w-0 flex-col">
        <span className="truncate text-[13.5px] leading-[18px] font-medium">
          {schematic.name}
        </span>
        <span className="text-muted-foreground group-hover:text-foreground group-disabled:text-muted-foreground truncate text-xs tabular-nums transition-colors">
          {sizeLine(schematic) ?? DAMAGED}
        </span>
      </span>
    </button>
  );
}

function LoadingTile() {
  return (
    <div className="flex flex-col gap-1.5">
      <Skeleton className="aspect-video w-full rounded-md" />
      <div className="flex h-[34px] flex-col justify-center gap-1.5">
        <Skeleton className="h-3 w-24" />
        <Skeleton className="h-3 w-32" />
      </div>
    </div>
  );
}

function shownIndex(
  viewing: Viewing | null,
  rows: SchematicRow[],
): number | null {
  if (viewing === null || rows.length === 0) return null;
  const found = rows.findIndex((row) => row.file === viewing.file);
  return found >= 0 ? found : Math.min(viewing.index, rows.length - 1);
}

export function SchematicsPage({
  instance,
  schematics,
  notice,
  onOpenScreenshots,
}: SchematicsPageProps) {
  const [viewing, setViewing] = useState<Viewing | null>(null);
  const [search, setSearch] = useState("");
  const thumbnails = useSchematicThumbnails(instance, schematics.rows);
  const thumbnailOf = (schematic: SchematicRow) => {
    const key = thumbnailKey(instance, schematic);
    const kept = thumbnails.broken.has(key) ? null : schematic.thumbnailUrl;
    return kept ?? thumbnails.drawn.get(key);
  };
  const rows = schematics.rows;
  const loading = rows === null && !schematics.failed;
  const openable = (rows ?? []).filter((row) => !row.damaged);
  const listed = (rows ?? []).filter((row) => nameMatches(row.name, search));
  const shown = shownIndex(viewing, openable);
  const taken = useMemo(
    () => new Set((rows ?? []).map((row) => row.name)),
    [rows],
  );
  const view = (index: number) => {
    const row = openable[index];
    if (row) setViewing({ file: row.file, index });
  };

  return (
    <>
      <TitledPage
        header={
          <>
            <h1 className="text-base font-semibold">Schematics</h1>
            <div className="flex-1" />
            <SearchField
              value={search}
              label="Search the schematics"
              className="w-55"
              onChange={setSearch}
            />
            <Button
              variant="outline"
              size="sm"
              className="ml-2"
              aria-label="Open the schematics folder"
              onClick={schematics.openFolder}
            >
              <FolderOpen />
              Files
            </Button>
            <Button
              variant="outline"
              size="sm"
              className="ml-2"
              aria-disabled={schematics.adding || undefined}
              onClick={schematics.add}
            >
              <Plus />
              Add
            </Button>
          </>
        }
        notice={notice}
      >
        <PagePanel label="Schematics">
          <DataTableScroller>
            {schematics.failed ? (
              <ErrorState onRetry={schematics.retry}>
                The schematics could not be read.
              </ErrorState>
            ) : loading ? (
              <div className={GRID} style={TILE_COLUMNS}>
                {Array.from({ length: LOADING_TILES }, (_, index) => (
                  <LoadingTile key={index} />
                ))}
              </div>
            ) : rows !== null && rows.length === 0 ? (
              <EmptyState title="No schematics yet">
                Save one in the game with Create's Schematic and Quill, or add a
                .nbt file with Add.
              </EmptyState>
            ) : listed.length === 0 ? (
              <EmptyState>No schematic matches the search</EmptyState>
            ) : (
              <ul className={GRID} style={TILE_COLUMNS}>
                {listed.map((schematic) => (
                  <li key={schematic.file} className="min-w-0">
                    <Tile
                      schematic={schematic}
                      thumbnail={thumbnailOf(schematic)}
                      thumbnailKey={thumbnailKey(instance, schematic)}
                      onBroken={thumbnails.markBroken}
                      onOpen={() =>
                        view(
                          openable.findIndex(
                            (row) => row.file === schematic.file,
                          ),
                        )
                      }
                    />
                  </li>
                ))}
              </ul>
            )}
          </DataTableScroller>
        </PagePanel>
      </TitledPage>
      {shown !== null && (
        <SchematicViewer
          key={instance}
          instance={instance}
          schematic={openable[shown]}
          position={shown + 1}
          count={openable.length}
          onStep={view}
          onClose={() => setViewing(null)}
          taken={taken}
          onDelete={() => schematics.remove(openable[shown].file)}
          onReveal={() => schematics.reveal(openable[shown].file)}
          onSaved={(file) =>
            void schematics
              .reload()
              .then(() => setViewing({ file, index: shown }))
          }
          onOpenScreenshots={onOpenScreenshots}
        />
      )}
    </>
  );
}
