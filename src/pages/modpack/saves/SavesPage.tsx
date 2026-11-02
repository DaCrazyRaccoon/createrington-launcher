import { useEffect, useRef, useState, type ReactNode } from "react";
import {
  Badge,
  Button,
  cn,
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
  Skeleton,
  Tabs,
} from "@createrington/ui";
import {
  Archive,
  Check,
  Copy,
  Earth,
  Ellipsis,
  FolderOpen,
  History,
  LoaderCircle,
  Pencil,
  RefreshCw,
  Sprout,
  SquareArrowOutUpRight,
  Trash2,
  X,
} from "lucide-react";
import type { MainAction } from "@/hooks/use-main-action";
import { useToday } from "@/hooks/use-today";
import {
  backupKey,
  worldKey,
  type SaveWork,
  type Saves,
} from "@/pages/modpack/saves/hooks/use-saves";
import { isCutOff } from "@/lib/cutOff";
import { BANNED_HINT } from "@/lib/mainAction";
import {
  backedUpLine,
  backupMatches,
  isNewerVersion,
  MODE_LABELS,
  newestBackupOf,
  playedLine,
  sizeLabel,
  worldMatches,
  type Backup,
  type WorldRow,
} from "@/lib/saves";
import { createShortcut } from "@/lib/shortcuts";
import { showFailure, showShortcutMade } from "@/lib/toasts";
import { trackWidths } from "@/lib/trackWidths";
import { whenLabel } from "@/lib/when";
import { DataTableScroller } from "@/components/ui/data-table";
import { Hint } from "@/components/ui/hint";
import { SearchField } from "@/components/ui/search-field";
import { StillImage } from "@/components/ui/still-image";
import { UnderlineTab, UnderlineTabsList } from "@/components/ui/tabs";
import { TitledPage } from "@/components/page-frame";
import {
  DeleteSaveDialog,
  type SaveDeletion,
} from "@/pages/modpack/saves/components/DeleteSaveDialog";
import { RenameWorldDialog } from "@/pages/modpack/saves/components/RenameWorldDialog";
import {
  RestoreBackupDialog,
  type Restoring,
} from "@/pages/modpack/saves/components/RestoreBackupDialog";

type SavesTab = "worlds" | "backups";

interface SavesPageProps {
  instance: string;
  saves: Saves;
  action: MainAction;
  gameElsewhere: boolean;
  notice: ReactNode;
}

interface Chip {
  text: string;
  className: string;
  hint?: string;
}

const PLAYING_HINT = "The game is running";
const BUSY_HINT = "The launcher is busy";
const CHANGING_HINT = "A world is being changed";
const NO_WORLD_HINT = "This zip holds no world";
const LOADING_ROWS = 4;
const COPIED_FOR_MS = 2000;

const WORK_LINES: Record<SaveWork, string> = {
  "backing-up": "Backing up",
  duplicating: "Duplicating",
  restoring: "Restoring",
};

const CHIP =
  "inline-flex h-5 shrink-0 items-center rounded-full px-2 text-[11px] font-medium tabular-nums";
const PLAIN_CHIP = "bg-secondary text-muted-foreground";
const TABS_SLOT =
  "order-2 h-10 basis-full justify-start @min-[760px]:order-none @min-[760px]:ml-7 @min-[760px]:h-13 @min-[760px]:basis-auto";
const TOOLS_SLOT =
  "order-1 ml-7 flex h-13 flex-1 items-center gap-3 @min-[760px]:order-none @min-[760px]:ml-0 @min-[760px]:flex-none";
const ROW = "border-border grid h-20 items-center border-b";
const ROW_PADDING = 24;
const ROW_GAP = 12;
const COLUMNS = [
  { width: 56, grow: 0 },
  { width: 150 },
  { width: 120, grow: 0.4 },
  { width: 120, grow: 0.4 },
  { width: 132, grow: 0 },
];
const TRACKS = trackWidths(
  COLUMNS,
  2 * ROW_PADDING + (COLUMNS.length - 1) * ROW_GAP,
);
const ROW_STYLE = {
  gridTemplateColumns: TRACKS.widths.join(" "),
  columnGap: ROW_GAP,
  paddingInline: ROW_PADDING,
};

function WorldIcon({ url }: { url: string | null }) {
  const [failed, setFailed] = useState<string | null>(null);
  return url && failed !== url ? (
    <StillImage
      src={url}
      alt=""
      draggable={false}
      className="size-14 rounded-md object-cover ring-1 ring-white/8"
      onError={() => setFailed(url)}
    />
  ) : (
    <span className="bg-muted text-muted-foreground flex size-14 items-center justify-center rounded-md">
      <Earth className="size-6" />
    </span>
  );
}

function CutOffName({ name, folder }: { name: string; folder?: string }) {
  const text = useRef<HTMLSpanElement>(null);
  return (
    <div className="flex min-w-0 items-baseline gap-2">
      <Hint text={name} side="top" when={() => isCutOff(text.current)}>
        <span
          ref={text}
          className="min-w-0 shrink truncate text-[15px] leading-5 font-semibold"
        >
          {name}
        </span>
      </Hint>
      {folder && (
        <span className="text-muted-foreground min-w-0 shrink-[2] truncate text-xs">
          {folder}
        </span>
      )}
    </div>
  );
}

function chipsOf(world: WorldRow, minecraft: string | null): Chip[] {
  const chips: Chip[] = [];
  if (world.damaged) {
    chips.push({
      text: "Unreadable",
      className: "bg-destructive/15 text-destructive",
      hint: "Its level.dat could not be read",
    });
  }
  if (world.version) {
    chips.push(
      isNewerVersion(world.version, minecraft)
        ? {
            text: world.version,
            className: "bg-primary/15 text-primary",
            hint: `Made in a newer Minecraft than this modpack's ${minecraft}. It may not load.`,
          }
        : { text: world.version, className: PLAIN_CHIP },
    );
  }
  if (world.hardcore) {
    chips.push({
      text: "Hardcore",
      className: "bg-destructive/15 text-destructive",
    });
  } else if (world.mode) {
    chips.push({ text: MODE_LABELS[world.mode], className: PLAIN_CHIP });
  }
  if (world.cheats) chips.push({ text: "Cheats", className: PLAIN_CHIP });
  return chips;
}

function Chips({ chips }: { chips: Chip[] }) {
  return (
    <div className="flex h-5 min-w-0 flex-wrap items-center gap-x-1.5 gap-y-2 overflow-hidden">
      {chips.map((chip) =>
        chip.hint ? (
          <Hint key={chip.text} text={chip.hint} side="bottom">
            <span tabIndex={0} className={cn(CHIP, chip.className)}>
              {chip.text}
            </span>
          </Hint>
        ) : (
          <span key={chip.text} className={cn(CHIP, chip.className)}>
            {chip.text}
          </span>
        ),
      )}
    </div>
  );
}

function TwoLines({
  top,
  bottom,
  bottomClassName,
}: {
  top: ReactNode;
  bottom: ReactNode;
  bottomClassName?: string;
}) {
  return (
    <div className="flex min-w-0 flex-col gap-0.5">
      <span className="truncate text-[13px] leading-[18px] tabular-nums">
        {top}
      </span>
      <span
        className={cn(
          "text-muted-foreground flex h-4 min-w-0 items-center gap-1 truncate text-xs tabular-nums",
          bottomClassName,
        )}
      >
        {bottom}
      </span>
    </div>
  );
}

function Working({ work }: { work: SaveWork }) {
  return (
    <>
      <LoaderCircle className="size-3 shrink-0 animate-spin" />
      <span className="truncate">{WORK_LINES[work]}</span>
    </>
  );
}

function RowButton({
  label,
  name,
  reason,
  onClick,
}: {
  label: string;
  name: string;
  reason: string | null;
  onClick: () => void;
}) {
  const usable = reason === null;
  return (
    <Hint text={reason ?? ""} side="top" when={() => reason !== null}>
      <Button
        variant="outline"
        size="sm"
        aria-label={`${label} ${name}`}
        aria-disabled={!usable || undefined}
        className={cn("min-w-24", !usable && "opacity-50")}
        onClick={usable ? onClick : undefined}
      >
        {label}
      </Button>
    </Hint>
  );
}

function RowMenu({ name, children }: { name: string; children: ReactNode }) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label={`Actions for ${name}`}
        >
          <Ellipsis />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="min-w-48">
        {children}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

function LoadingRow() {
  return (
    <div className={ROW} style={ROW_STYLE}>
      <Skeleton className="size-14 rounded-md" />
      <div className="flex flex-col gap-2">
        <Skeleton className="h-4 w-40" />
        <Skeleton className="h-4 w-32 rounded-full" />
      </div>
      <Skeleton className="h-3.5 w-24" />
      <Skeleton className="h-3.5 w-16" />
      <div />
    </div>
  );
}

function Message({ title, text }: { title: string; text: string }) {
  return (
    <div className="text-muted-foreground flex flex-col items-center gap-1 px-4 py-8 text-center">
      <p className="text-foreground font-medium">{title}</p>
      <p>{text}</p>
    </div>
  );
}

export function SavesPage({
  instance,
  saves,
  action,
  gameElsewhere,
  notice,
}: SavesPageProps) {
  const [tab, setTab] = useState<SavesTab>("worlds");
  const [search, setSearch] = useState("");
  const [backupsOf, setBackupsOf] = useState<WorldRow | null>(null);
  const [renaming, setRenaming] = useState<WorldRow | null>(null);
  const [deletion, setDeletion] = useState<SaveDeletion | null>(null);
  const [restoring, setRestoring] = useState<Restoring | null>(null);
  const [copied, setCopied] = useState<string | null>(null);
  const copiedTimer = useRef<ReturnType<typeof setTimeout> | undefined>(
    undefined,
  );
  const scroller = useRef<HTMLDivElement>(null);

  useEffect(() => () => clearTimeout(copiedTimer.current), []);
  const today = useToday();
  const now = new Date(today);
  const { worlds, backups, sizes, working } = saves;
  const loading = (worlds === null || backups === null) && !saves.failed;
  const allBackups = backups ?? [];
  const changing = Object.keys(working).length > 0;
  const locked = action.playing;
  const minecraft = action.game?.minecraftVersion ?? null;
  const worldAt = new Map((worlds ?? []).map((world) => [world.folder, world]));

  const shownWorlds = (worlds ?? []).filter((world) =>
    worldMatches(world, search),
  );
  const shownBackups = allBackups.filter(
    (backup) =>
      (backupsOf === null || backup.folder === backupsOf.folder) &&
      backupMatches(
        backup,
        search,
        backup.folder ? worldAt.get(backup.folder)?.name : undefined,
      ),
  );
  const changeReason = locked ? PLAYING_HINT : changing ? CHANGING_HINT : null;
  const playReason =
    action.playing || gameElsewhere
      ? PLAYING_HINT
      : action.busy
        ? BUSY_HINT
        : action.door === "banned"
          ? BANNED_HINT
          : changing
            ? CHANGING_HINT
            : null;
  const playLabel = action.busy ? "Play" : action.label;

  function changeTab(next: string) {
    setTab(next as SavesTab);
    setSearch("");
    setBackupsOf(null);
    scroller.current?.scrollTo({ top: 0 });
  }

  function changeSearch(next: string) {
    setSearch(next);
    scroller.current?.scrollTo({ top: 0 });
  }

  function showBackupsOf(world: WorldRow) {
    setTab("backups");
    setSearch("");
    setBackupsOf(world);
    scroller.current?.scrollTo({ top: 0 });
  }

  function copySeed(world: WorldRow) {
    if (!world.seed) return;
    navigator.clipboard
      .writeText(world.seed)
      .then(() => {
        setCopied(world.folder);
        clearTimeout(copiedTimer.current);
        copiedTimer.current = setTimeout(() => setCopied(null), COPIED_FOR_MS);
      })
      .catch(() => undefined);
  }

  function askDeleteWorld(world: WorldRow) {
    const count = allBackups.filter(
      (backup) => backup.folder === world.folder,
    ).length;
    setDeletion({
      title: `Delete ${world.name}?`,
      description:
        count === 0
          ? "The world goes to the recycle bin. It has no backup."
          : `The world goes to the recycle bin. Its ${count === 1 ? "backup stays" : `${count} backups stay`} in the backups folder.`,
      confirm: () => void saves.remove(world.folder),
    });
  }

  function askDeleteBackup(backup: Backup) {
    setDeletion({
      title: "Delete this backup?",
      description: `${backup.file} goes to the recycle bin.`,
      confirm: () => void saves.removeBackup(backup.file),
    });
  }

  function worldItem(world: WorldRow) {
    const work = working[worldKey(world.folder)];
    const newest = newestBackupOf(allBackups, world.folder);
    const count = allBackups.filter(
      (backup) => backup.folder === world.folder,
    ).length;
    const size = sizes?.[world.folder];
    const played = playedLine(world.playedSeconds);
    return (
      <li
        key={world.folder}
        data-row-key={world.folder}
        className={ROW}
        style={ROW_STYLE}
      >
        <WorldIcon url={world.iconUrl} />
        <div className="flex min-w-0 flex-col gap-1.5">
          <CutOffName
            name={world.name}
            folder={world.folder !== world.name ? world.folder : undefined}
          />
          <Chips chips={chipsOf(world, minecraft)} />
        </div>
        <TwoLines
          top={
            world.lastPlayedMs
              ? whenLabel(new Date(world.lastPlayedMs), now)
              : "Not played yet"
          }
          bottom={played}
        />
        <TwoLines
          top={
            size === undefined ? (
              <Skeleton className="inline-block h-3 w-12 align-middle" />
            ) : (
              sizeLabel(size)
            )
          }
          bottom={
            work ? (
              <Working work={work} />
            ) : newest ? (
              backedUpLine(newest.madeAt, now)
            ) : (
              "No backup"
            )
          }
          bottomClassName={!work && !newest ? "text-muted-foreground/60" : ""}
        />
        <div className="flex items-center justify-end gap-1">
          {world.inGame ? (
            <span className="flex w-24 justify-center">
              <Badge
                variant="outline"
                className="border-success/30 bg-success/10 text-success gap-1.5"
              >
                <span className="bg-success size-1.5 rounded-full" />
                In game
              </Badge>
            </span>
          ) : (
            <RowButton
              label={playLabel}
              name={world.name}
              reason={playReason}
              onClick={() => action.playWorld(world.folder)}
            />
          )}
          <RowMenu name={world.name}>
            {changeReason && (
              <DropdownMenuLabel className="text-muted-foreground text-xs font-normal">
                {changeReason}
              </DropdownMenuLabel>
            )}
            <DropdownMenuItem
              disabled={changeReason !== null}
              onSelect={() => void saves.backUp(world.folder)}
            >
              <Archive />
              Back up
            </DropdownMenuItem>
            <DropdownMenuItem onSelect={() => showBackupsOf(world)}>
              <History />
              Backups
              <span className="text-muted-foreground ml-auto tabular-nums">
                {count}
              </span>
            </DropdownMenuItem>
            <DropdownMenuSeparator />
            <DropdownMenuItem
              disabled={changeReason !== null}
              onSelect={() => void saves.duplicate(world.folder)}
            >
              <Copy />
              Duplicate
            </DropdownMenuItem>
            <DropdownMenuItem
              disabled={changeReason !== null || world.damaged}
              onSelect={() => setRenaming(world)}
            >
              <Pencil />
              Rename
            </DropdownMenuItem>
            <DropdownMenuItem
              disabled={!world.seed}
              onSelect={(event) => {
                event.preventDefault();
                copySeed(world);
              }}
            >
              {copied === world.folder ? (
                <Check className="text-success" />
              ) : (
                <Sprout />
              )}
              {copied === world.folder ? "Seed copied" : "Copy seed"}
            </DropdownMenuItem>
            <DropdownMenuItem onSelect={() => saves.openWorld(world.folder)}>
              <FolderOpen />
              Open folder
            </DropdownMenuItem>
            <DropdownMenuItem
              disabled={world.damaged}
              onSelect={() =>
                createShortcut(instance, world.name, { world: world.folder })
                  .then(showShortcutMade)
                  .catch(showFailure)
              }
            >
              <SquareArrowOutUpRight />
              Create shortcut
            </DropdownMenuItem>
            <DropdownMenuSeparator />
            <DropdownMenuItem
              variant="destructive"
              disabled={changeReason !== null}
              onSelect={() => askDeleteWorld(world)}
            >
              <Trash2 />
              Delete
            </DropdownMenuItem>
          </RowMenu>
        </div>
      </li>
    );
  }

  function backupItem(backup: Backup) {
    const world = backup.folder ? (worldAt.get(backup.folder) ?? null) : null;
    const name =
      backup.name ?? backup.folder ?? backup.file.replace(/\.zip$/i, "");
    const work = working[backupKey(backup.file)];
    const made = whenLabel(new Date(backup.madeAt * 1000), now);
    const reason =
      backup.folder === null ? NO_WORLD_HINT : (changeReason ?? null);
    return (
      <li
        key={backup.file}
        data-row-key={backup.file}
        className={ROW}
        style={ROW_STYLE}
      >
        <WorldIcon url={world?.iconUrl ?? null} />
        <div className="flex min-w-0 flex-col gap-0.5">
          <CutOffName name={name} />
          <span className="text-muted-foreground truncate text-xs">
            {backup.file}
          </span>
        </div>
        <TwoLines
          top={made}
          bottom={
            work ? (
              <Working work={work} />
            ) : backup.folder === null ? (
              "Not a world"
            ) : world ? (
              `Folder: ${backup.folder}`
            ) : (
              "World deleted"
            )
          }
        />
        <TwoLines top={sizeLabel(backup.bytes)} bottom={null} />
        <div className="flex items-center justify-end gap-1">
          <RowButton
            label="Restore"
            name={name}
            reason={reason}
            onClick={() => setRestoring({ backup, label: made, world })}
          />
          <RowMenu name={backup.file}>
            <DropdownMenuItem onSelect={() => saves.revealBackup(backup.file)}>
              <FolderOpen />
              Show in Files
            </DropdownMenuItem>
            <DropdownMenuSeparator />
            {changing && (
              <DropdownMenuLabel className="text-muted-foreground text-xs font-normal">
                {CHANGING_HINT}
              </DropdownMenuLabel>
            )}
            <DropdownMenuItem
              variant="destructive"
              disabled={changing}
              onSelect={() => askDeleteBackup(backup)}
            >
              <Trash2 />
              Delete
            </DropdownMenuItem>
          </RowMenu>
        </div>
      </li>
    );
  }

  const onWorlds = tab === "worlds";
  const rows = onWorlds ? shownWorlds : shownBackups;
  const total = onWorlds ? (worlds?.length ?? 0) : allBackups.length;

  return (
    <Tabs value={tab} className="contents" onValueChange={changeTab}>
      <TitledPage
        wraps
        header={
          <>
            <h1 className="text-base font-semibold">Saves</h1>
            <UnderlineTabsList className={TABS_SLOT}>
              <UnderlineTab value="worlds">
                Worlds
                {worlds !== null && (
                  <span className="text-muted-foreground font-normal tabular-nums">
                    ({worlds.length})
                  </span>
                )}
              </UnderlineTab>
              <UnderlineTab value="backups">
                Backups
                {backups !== null && (
                  <span className="text-muted-foreground font-normal tabular-nums">
                    ({backups.length})
                  </span>
                )}
              </UnderlineTab>
            </UnderlineTabsList>
            <div className="hidden flex-1 @min-[760px]:block" />
            <div className={TOOLS_SLOT}>
              {!onWorlds && backupsOf && (
                <span className="bg-secondary inline-flex h-8 max-w-56 min-w-0 shrink items-center gap-1 rounded-md pr-1 pl-2.5 text-[13px]">
                  <span className="truncate">Backups of {backupsOf.name}</span>
                  <Button
                    type="button"
                    variant="ghost"
                    size="icon-xs"
                    aria-label="Show every backup"
                    className="text-muted-foreground hover:text-foreground hover:bg-transparent dark:hover:bg-transparent"
                    onClick={() => setBackupsOf(null)}
                  >
                    <X />
                  </Button>
                </span>
              )}
              <SearchField
                value={search}
                label={onWorlds ? "Search the worlds" : "Search the backups"}
                className="flex-1 @min-[760px]:w-55 @min-[760px]:flex-none"
                onChange={changeSearch}
              />
              <Button
                variant="outline"
                size="sm"
                aria-label={
                  onWorlds ? "Open the saves folder" : "Open the backups folder"
                }
                onClick={() => saves.openFolder(!onWorlds)}
              >
                <FolderOpen />
                Files
              </Button>
              <Hint text="Refresh" side="bottom">
                <Button
                  variant="outline"
                  size="sm"
                  aria-label={
                    onWorlds ? "Refresh the worlds" : "Refresh the backups"
                  }
                  aria-disabled={saves.refreshing || undefined}
                  onClick={saves.refresh}
                >
                  <RefreshCw
                    className={cn(saves.refreshing && "animate-spin")}
                  />
                </Button>
              </Hint>
            </div>
          </>
        }
        notice={notice}
      >
        <section aria-label="Saves" className="relative flex min-h-0 flex-1">
          <div className="bg-card border-border flex min-w-0 flex-1 flex-col overflow-hidden border-t">
            <DataTableScroller ref={scroller}>
              {saves.failed ? (
                <div className="text-destructive flex flex-col items-center gap-3 px-4 py-8 text-center">
                  <p>The worlds could not be read.</p>
                  <Button
                    variant="outline"
                    size="sm"
                    className="mb-1"
                    onClick={saves.retry}
                  >
                    Try again
                  </Button>
                </div>
              ) : loading ? (
                <div
                  className="@container"
                  style={{ minWidth: TRACKS.minWidth }}
                >
                  {Array.from({ length: LOADING_ROWS }, (_, index) => (
                    <LoadingRow key={index} />
                  ))}
                </div>
              ) : total === 0 && onWorlds ? (
                <Message
                  title="No worlds yet"
                  text="Create one in the game under Singleplayer. It shows up here the next time you open this page."
                />
              ) : total === 0 ? (
                <Message
                  title="No backups yet"
                  text="Back up a world from its menu, or with Make Backup in the game's Edit World screen."
                />
              ) : rows.length === 0 && !onWorlds && backupsOf && !search ? (
                <Message
                  title={`No backups of ${backupsOf.name} yet`}
                  text="Back it up from its menu on the Worlds tab."
                />
              ) : rows.length === 0 ? (
                <p className="text-muted-foreground px-4 py-8 text-center">
                  Nothing matches.
                </p>
              ) : (
                <ul
                  className="@container"
                  style={{ minWidth: TRACKS.minWidth }}
                >
                  {onWorlds
                    ? shownWorlds.map(worldItem)
                    : shownBackups.map(backupItem)}
                </ul>
              )}
            </DataTableScroller>
          </div>
        </section>
      </TitledPage>
      <RenameWorldDialog
        world={renaming}
        onClose={() => setRenaming(null)}
        onRename={(folder, name) => void saves.rename(folder, name)}
      />
      <DeleteSaveDialog deletion={deletion} onClose={() => setDeletion(null)} />
      <RestoreBackupDialog
        restoring={restoring}
        onClose={() => setRestoring(null)}
        onRestore={(file, how) => void saves.restore(file, how)}
      />
    </Tabs>
  );
}
