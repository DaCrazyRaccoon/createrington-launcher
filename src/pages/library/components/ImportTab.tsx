import { useRef } from "react";
import { Button, cn, Input, Skeleton } from "@createrington/ui";
import { ChevronRight, FileUp, LoaderCircle, Search, X } from "lucide-react";
import { siteLabel } from "@/lib/contents";
import {
  gameLine,
  OTHER_LAUNCHERS,
  packLine,
  playedOn,
  worldsLine,
  type FoundInstance,
  type OtherLauncher,
} from "@/lib/importing";
import { packGameLine } from "@/lib/modpacks";
import { useToday } from "@/hooks/use-today";
import { ContentIcon, PackageTile } from "@/components/content-tiles";
import { CurseforgeUnavailable } from "@/components/curseforge-unavailable";
import { Notice } from "@/components/ui/notice";
import { DialogBottom as Footer } from "@/pages/modpack/contents/components/content-dialog";
import type { Importing, ImportSource } from "@/pages/library/hooks/use-import";
import type { PackFile } from "@/pages/library/hooks/use-pack-file";

const ROW =
  "grid h-14 w-full grid-cols-[minmax(0,1fr)_5rem_4.5rem_1.5rem] items-center";
const LOADING_ROWS = 4;
const NOT_INSTALLED: Record<OtherLauncher, string> = {
  curseforge: "The CurseForge app is not installed on this computer.",
  modrinth: "The Modrinth App is not installed on this computer.",
  prism: "Prism Launcher is not installed on this computer.",
};
const NOTHING_FOUND: Record<OtherLauncher, string> = {
  curseforge: "The CurseForge app has no instances.",
  modrinth: "The Modrinth App has no instances.",
  prism: "Prism Launcher has no instances.",
};

function RailButton({
  label,
  count,
  current,
  onClick,
}: {
  label: string;
  count: string;
  current: boolean;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      aria-current={current ? "true" : undefined}
      className={cn(
        "focus-visible:outline-ring flex h-9 w-full items-center gap-2 rounded-lg px-2.5 text-left text-[13px] font-medium outline-none focus-visible:outline-2",
        current
          ? "bg-accent text-foreground"
          : "text-muted-foreground hover:bg-accent/50 hover:text-foreground",
      )}
      onClick={onClick}
    >
      <span className="min-w-0 flex-1 truncate">{label}</span>
      <span className="text-muted-foreground text-xs tabular-nums">
        {count}
      </span>
    </button>
  );
}

function Rail({ importing }: { importing: Importing }) {
  return (
    <nav
      aria-label="Import from"
      className="border-border flex w-47 shrink-0 flex-col gap-0.5 border-r px-2 py-3"
    >
      <p className="text-muted-foreground px-2 pt-1 pb-1.5 text-xs font-semibold tracking-wider uppercase">
        Launchers
      </p>
      {OTHER_LAUNCHERS.map(({ id, label }) => {
        const scan = importing.scans[id];
        const count =
          scan && scan !== "failed" && scan.installed
            ? String(scan.found.length)
            : "";
        return (
          <RailButton
            key={id}
            label={label}
            count={count}
            current={importing.source === id}
            onClick={() => importing.setSource(id)}
          />
        );
      })}
      <div className="bg-border mx-1 my-2 h-px" />
      <RailButton
        label="Modpack file"
        count=""
        current={importing.source === "file"}
        onClick={() => importing.setSource("file")}
      />
    </nav>
  );
}

function LoadingRows() {
  return (
    <>
      {Array.from({ length: LOADING_ROWS }, (_, index) => (
        <div key={index} className={cn(ROW, "border-border/60 border-b pl-4")}>
          <div className="flex items-center gap-3">
            <Skeleton className="size-9 rounded-md" />
            <div className="flex flex-col gap-1.5">
              <Skeleton className="h-3.5 w-40" />
              <Skeleton className="h-3 w-56" />
            </div>
          </div>
        </div>
      ))}
    </>
  );
}

function FoundRow({
  found,
  today,
  onPick,
}: {
  found: FoundInstance;
  today: number;
  onPick: () => void;
}) {
  return (
    <button
      type="button"
      aria-label={`Import ${found.name}`}
      className={cn(
        ROW,
        "border-border/60 hover:bg-accent/40 focus-visible:outline-ring border-b pr-3 pl-4 text-left outline-none focus-visible:outline-2 focus-visible:-outline-offset-2",
      )}
      onClick={onPick}
    >
      <span className="flex min-w-0 items-center gap-3 pr-3">
        <ContentIcon sources={[found.iconUrl]} className="size-9" />
        <span className="flex min-w-0 flex-col">
          <span className="truncate leading-[18px] font-medium">
            {found.name}
          </span>
          <span className="text-muted-foreground truncate text-xs leading-4">
            {packLine(found)} · {gameLine(found)}
          </span>
        </span>
      </span>
      <span className="text-muted-foreground text-[13px] whitespace-nowrap tabular-nums">
        {worldsLine(found.worlds)}
      </span>
      <span className="text-muted-foreground text-right text-[13px] whitespace-nowrap tabular-nums">
        {playedOn(found.lastPlayed, new Date(today))}
      </span>
      <ChevronRight className="text-muted-foreground size-4 justify-self-end" />
    </button>
  );
}

function LauncherPane({
  launcher,
  importing,
}: {
  launcher: OtherLauncher;
  importing: Importing;
}) {
  const searchInput = useRef<HTMLInputElement>(null);
  const today = useToday();
  const scan = importing.scans[launcher];
  const label = OTHER_LAUNCHERS.find(({ id }) => id === launcher)?.label;
  const notInstalled =
    scan !== undefined && scan !== "failed" && !scan.installed;
  const empty =
    scan !== undefined && scan !== "failed" && scan.found.length === 0;
  return (
    <>
      <div className="relative shrink-0 px-4 py-3">
        <Search className="text-muted-foreground pointer-events-none absolute top-1/2 left-6.5 size-4 -translate-y-1/2" />
        <Input
          ref={searchInput}
          value={importing.query}
          placeholder={`Search instances in the ${label}`}
          aria-label={`Search the instances of the ${label}`}
          className="h-8 pr-8 pl-8"
          disabled={notInstalled || empty}
          onChange={(event) => importing.setQuery(event.target.value)}
        />
        {importing.query && (
          <Button
            type="button"
            variant="ghost"
            size="icon-xs"
            aria-label="Clear search"
            className="text-muted-foreground hover:text-foreground absolute top-1/2 right-5 -translate-y-1/2 hover:bg-transparent dark:hover:bg-transparent"
            onClick={() => {
              importing.setQuery("");
              searchInput.current?.focus();
            }}
          >
            <X />
          </Button>
        )}
      </div>
      <div className="border-border min-h-0 flex-1 overflow-y-auto border-t">
        {scan === undefined ? (
          <LoadingRows />
        ) : notInstalled ? (
          <p className="text-muted-foreground px-4 py-8 text-center">
            {NOT_INSTALLED[launcher]}
          </p>
        ) : empty ? (
          <p className="text-muted-foreground px-4 py-8 text-center">
            {NOTHING_FOUND[launcher]}
          </p>
        ) : importing.shown && importing.shown.length === 0 ? (
          <p className="text-muted-foreground px-4 py-8 text-center">
            Nothing matches.
          </p>
        ) : (
          importing.shown?.map((found) => (
            <FoundRow
              key={found.folder}
              found={found}
              today={today}
              onPick={() => importing.pick(found)}
            />
          ))
        )}
      </div>
    </>
  );
}

function FilePane({ file }: { file: PackFile }) {
  const preview = file.preview;
  if (file.path && preview) {
    return (
      <div className="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto px-4 py-4">
        <div className="border-border bg-muted/40 flex items-center gap-3 rounded-lg border p-3 text-sm">
          <PackageTile className="size-9" />
          <div className="flex min-w-0 flex-1 flex-col gap-0.5">
            <span className="truncate leading-[18px] font-medium">
              {preview.name}
            </span>
            <span className="text-muted-foreground truncate text-xs leading-4">
              {siteLabel(preview.site)} · {preview.version} ·{" "}
              {packGameLine(preview.game)} · {preview.files}{" "}
              {preview.files === 1 ? "file" : "files"}
            </span>
          </div>
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label="Choose another file"
            className="text-muted-foreground"
            disabled={file.adding}
            onClick={file.clear}
          >
            <X />
          </Button>
        </div>
        <p className="text-muted-foreground truncate text-[13px]">
          {file.path}
        </p>
      </div>
    );
  }
  return (
    <div
      className={cn(
        "text-muted-foreground m-4 flex min-h-0 flex-1 flex-col items-center justify-center gap-2.5 rounded-lg border border-dashed text-center",
        file.dragging ? "border-primary bg-primary/5" : "border-border",
      )}
    >
      {file.reading ? (
        <LoaderCircle className="size-9 animate-spin" />
      ) : (
        <FileUp className="size-9" />
      )}
      <span className="text-foreground font-medium">
        Drop a modpack file here
      </span>
      <span className="text-[13px]">
        A CurseForge .zip export or a Modrinth .mrpack file
      </span>
      <Button
        variant="outline"
        size="sm"
        className="mt-2"
        disabled={file.reading}
        onClick={file.choose}
      >
        Choose file
      </Button>
    </div>
  );
}

function footerLine(importing: Importing, source: ImportSource | null): string {
  if (source === null || source === "file") return "";
  const scan = importing.scans[source];
  if (!scan || scan === "failed" || !scan.installed) return "";
  const label = OTHER_LAUNCHERS.find(({ id }) => id === source)?.label;
  const count = scan.found.length;
  return `${count} ${count === 1 ? "instance" : "instances"} in the ${label}`;
}

export function ImportTab({
  importing,
  file,
  noCurseforge,
  onClose,
  onOpenSettings,
}: {
  importing: Importing;
  file: PackFile;
  noCurseforge: boolean;
  onClose: () => void;
  onOpenSettings: () => void;
}) {
  const source = importing.source;
  const fromFile = source === "file";
  const unavailable =
    fromFile && noCurseforge && file.preview?.site === "curseforge";
  const failure = fromFile ? file.failure : importing.failure;
  return (
    <>
      <div className="flex min-h-0 flex-1">
        <Rail importing={importing} />
        <div className="flex min-w-0 flex-1 flex-col">
          {source === null ? (
            <div className="border-border mt-14 min-h-0 flex-1 border-t">
              <LoadingRows />
            </div>
          ) : fromFile ? (
            <FilePane file={file} />
          ) : (
            <LauncherPane launcher={source} importing={importing} />
          )}
        </div>
      </div>
      {failure ? (
        <div className="border-border flex shrink-0 justify-end border-t px-5 py-3">
          <Notice title={failure}>
            <Button
              variant="outline"
              size="sm"
              onClick={
                fromFile ? file.dismissFailure : importing.dismissFailure
              }
            >
              Dismiss
            </Button>
          </Notice>
        </div>
      ) : (
        unavailable && (
          <div className="border-border flex shrink-0 justify-end border-t px-5 py-3">
            <CurseforgeUnavailable onOpenSettings={onOpenSettings} />
          </div>
        )
      )}
      <Footer>
        <p className="text-muted-foreground mr-auto text-xs">
          {footerLine(importing, source)}
        </p>
        <Button variant="outline" size="sm" onClick={onClose}>
          Cancel
        </Button>
        {fromFile && (
          <Button
            size="sm"
            className="w-17"
            disabled={!file.preview || file.adding || unavailable}
            onClick={file.add}
          >
            {file.adding ? <LoaderCircle className="animate-spin" /> : "Add"}
          </Button>
        )}
      </Footer>
    </>
  );
}
