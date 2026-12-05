import { i18n, type MessageDescriptor } from "@lingui/core";
import { msg, plural, t } from "@lingui/core/macro";
import { Button, cn, Skeleton, Spinner } from "@createrington/ui";
import { ChevronRight, FileUp, X } from "lucide-react";
import { siteLabel } from "@/lib/contents";
import {
  gameOfFound,
  OTHER_LAUNCHERS,
  packLine,
  lastPlayedLabel,
  worldsLine,
  type FoundInstance,
  type OtherLauncher,
} from "@/lib/importing";
import { gameLine } from "@/lib/loaders";
import { useToday } from "@/hooks/use-today";
import { ContentIcon, PackageTile } from "@/components/content-tiles";
import { CurseforgeUnavailable } from "@/components/curseforge-unavailable";
import { IconButton } from "@/components/ui/icon-button";
import { Caption } from "@/components/ui/caption";
import { DialogBottom, DialogNotice } from "@/components/ui/dialog";
import { EmptyState } from "@/components/ui/empty-state";
import { SummaryCard } from "@/components/ui/info-card";
import { ListRow, ListRowButton } from "@/components/ui/list-row";
import { NavItem } from "@/components/ui/nav-item";
import { Notice } from "@/components/ui/notice";
import { SearchField } from "@/components/ui/search-field";
import type { Importing, ImportSource } from "@/pages/library/hooks/use-import";
import type { PackFile } from "@/pages/library/hooks/use-pack-file";

const ROW = "grid-cols-[minmax(0,1fr)_5rem_4.5rem_1.5rem]";
const LOADING_ROWS = 4;
const NOT_INSTALLED: Record<OtherLauncher, MessageDescriptor> = {
  curseforge: msg`The CurseForge app is not installed.`,
  modrinth: msg`The Modrinth App is not installed.`,
  prism: msg`Prism Launcher is not installed.`,
};
const NOTHING_FOUND = msg`No instances`;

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
    <NavItem current={current} onClick={onClick}>
      <span className="min-w-0 flex-1 truncate">{label}</span>
      <span className="text-muted-foreground text-xs tabular-nums">
        {count}
      </span>
    </NavItem>
  );
}

function Rail({ importing }: { importing: Importing }) {
  return (
    <nav
      aria-label={t({
        message: "Import from",
        comment: "Label of the list of launchers and the modpack file",
      })}
      className="border-border flex w-47 shrink-0 flex-col gap-0.5 border-r px-2 py-3"
    >
      <Caption className="px-2 pt-1 pb-1.5">{t`Launchers`}</Caption>
      {OTHER_LAUNCHERS.map(({ id, label }) => {
        const scan = importing.scans[id];
        const count =
          scan && scan !== "failed" && scan.installed
            ? String(scan.found.length)
            : "";
        return (
          <RailButton
            key={id}
            label={i18n._(label)}
            count={count}
            current={importing.source === id}
            onClick={() => importing.setSource(id)}
          />
        );
      })}
      <div className="bg-border mx-1 my-2 h-px" />
      <RailButton
        label={t`Modpack file`}
        count=""
        current={importing.source === "file"}
        onClick={() => importing.setSource("file")}
      />
    </nav>
  );
}

function LoadingRows() {
  return (
    <div aria-busy="true">
      {Array.from({ length: LOADING_ROWS }, (_, index) => (
        <ListRow key={index} className={cn(ROW, "pl-4")}>
          <div className="flex items-center gap-3">
            <Skeleton className="size-9 rounded-md" />
            <div className="flex flex-col gap-1.5">
              <Skeleton className="h-3.5 w-40" />
              <Skeleton className="h-3 w-56" />
            </div>
          </div>
        </ListRow>
      ))}
    </div>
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
  const name = found.name;
  const modpack = packLine(found);
  const game = gameLine(gameOfFound(found));
  return (
    <ListRowButton
      label={t`Import ${name}`}
      className={cn(ROW, "pr-3 pl-4")}
      onClick={onPick}
    >
      <span className="flex min-w-0 items-center gap-3 pr-3">
        <ContentIcon sources={[found.iconUrl]} className="size-9" />
        <span className="flex min-w-0 flex-col">
          <span className="truncate leading-[18px] font-medium">
            {found.name}
          </span>
          <span className="text-muted-foreground truncate text-xs leading-4">
            {t`${modpack} · ${game}`}
          </span>
        </span>
      </span>
      <span className="text-muted-foreground text-[13px] whitespace-nowrap tabular-nums">
        {worldsLine(found.worlds)}
      </span>
      <span className="text-muted-foreground text-right text-[13px] whitespace-nowrap tabular-nums">
        {lastPlayedLabel(found.lastPlayed, new Date(today))}
      </span>
      <ChevronRight className="text-muted-foreground size-4 justify-self-end" />
    </ListRowButton>
  );
}

function LauncherPane({
  launcher,
  importing,
}: {
  launcher: OtherLauncher;
  importing: Importing;
}) {
  const today = useToday();
  const scan = importing.scans[launcher];
  const notInstalled =
    scan !== undefined && scan !== "failed" && !scan.installed;
  const empty =
    scan !== undefined && scan !== "failed" && scan.found.length === 0;
  return (
    <>
      <div className="shrink-0 px-4 py-3">
        <SearchField
          value={importing.query}
          label={t`Search instances`}
          placeholder={t`Search instances`}
          disabled={notInstalled || empty}
          onChange={importing.setQuery}
        />
      </div>
      <div className="border-border min-h-0 flex-1 overflow-y-auto border-t">
        {scan === undefined ? (
          <LoadingRows />
        ) : notInstalled ? (
          <EmptyState>{i18n._(NOT_INSTALLED[launcher])}</EmptyState>
        ) : empty ? (
          <EmptyState>{i18n._(NOTHING_FOUND)}</EmptyState>
        ) : importing.shown && importing.shown.length === 0 ? (
          <EmptyState>{t`No results`}</EmptyState>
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
    const site = siteLabel(preview.site);
    const version = preview.version;
    const game = gameLine(preview.game);
    const files = preview.files;
    return (
      <div className="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto px-4 py-4">
        <SummaryCard
          icon={<PackageTile className="size-9" />}
          name={preview.name}
          line={
            <span className="truncate">
              {plural(files, {
                one: `${site} · ${version} · ${game} · # file`,
                other: `${site} · ${version} · ${game} · # files`,
              })}
            </span>
          }
          action={
            <IconButton
              label={t`Choose another file`}
              className="size-8"
              disabled={file.adding}
              onClick={file.clear}
            >
              <X />
            </IconButton>
          }
        />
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
        <Spinner className="size-9" />
      ) : (
        <FileUp className="size-9" />
      )}
      <span className="text-foreground font-medium">
        {t`Drop a modpack file here`}
      </span>
      <span className="text-[13px]">
        {t`CurseForge .zip or Modrinth .mrpack`}
      </span>
      <Button
        variant="outline"
        size="sm"
        className="mt-2"
        disabled={file.reading}
        onClick={file.choose}
      >
        {t({ message: "Browse", comment: "Button: picks a modpack file" })}
      </Button>
    </div>
  );
}

function footerLine(importing: Importing, source: ImportSource | null): string {
  if (source === null || source === "file") return "";
  const scan = importing.scans[source];
  if (!scan || scan === "failed" || !scan.installed) return "";
  const instances = scan.found.length;
  return plural(instances, {
    one: "# instance",
    other: "# instances",
  });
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
        <DialogNotice>
          <Notice title={failure}>
            <Button
              variant="outline"
              size="sm"
              onClick={
                fromFile ? file.dismissFailure : importing.dismissFailure
              }
            >
              {t`Dismiss`}
            </Button>
          </Notice>
        </DialogNotice>
      ) : (
        unavailable && (
          <DialogNotice>
            <CurseforgeUnavailable onOpenSettings={onOpenSettings} />
          </DialogNotice>
        )
      )}
      <DialogBottom>
        <p className="text-muted-foreground mr-auto text-xs">
          {footerLine(importing, source)}
        </p>
        <Button variant="outline" size="sm" onClick={onClose}>
          {t`Cancel`}
        </Button>
        {fromFile && (
          <Button
            size="sm"
            className="w-20"
            disabled={!file.preview || file.adding || unavailable}
            onClick={file.add}
          >
            {file.adding ? (
              <Spinner />
            ) : (
              t({
                message: "Import",
                context: "button",
                comment: "Button: starts the import",
              })
            )}
          </Button>
        )}
      </DialogBottom>
    </>
  );
}
