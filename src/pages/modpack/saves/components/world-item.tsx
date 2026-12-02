import {
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  Skeleton,
} from "@createrington/ui";
import {
  Archive,
  Check,
  Copy,
  FolderOpen,
  History,
  Pencil,
  Sprout,
  SquareArrowOutUpRight,
  Trash2,
} from "lucide-react";
import { i18n } from "@lingui/core";
import { t } from "@lingui/core/macro";
import { worldKey, type Saves } from "@/pages/modpack/saves/hooks/use-saves";
import {
  backedUpLine,
  isNewerVersion,
  MODE_LABELS,
  newestBackupOf,
  playedLine,
  type Backup,
  type WorldRow,
} from "@/lib/saves";
import { sizeLabel, whenLabel } from "@/lib/format";
import { createShortcut } from "@/lib/shortcuts";
import { showFailure, showShortcutMade } from "@/components/toasts/show";
import { Hint } from "@/components/ui/hint";
import { Pill, type PillTone } from "@/components/ui/pill";
import {
  CutOffName,
  RowButton,
  RowMenu,
  SaveRow,
  TwoLines,
  WorldIcon,
  Working,
} from "@/pages/modpack/saves/components/save-row";

interface Chip {
  text: string;
  tone: PillTone;
  hint?: string;
}

function chipsOf(world: WorldRow, minecraft: string | null): Chip[] {
  const chips: Chip[] = [];
  if (world.damaged) {
    chips.push({
      text: t`Unreadable`,
      tone: "destructive",
      hint: t`Could not read level.dat`,
    });
  }
  if (world.version) {
    const instanceVersion = minecraft ?? "";
    chips.push(
      isNewerVersion(world.version, minecraft)
        ? {
            text: world.version,
            tone: "primary",
            hint: t`Newer than this instance's Minecraft ${instanceVersion}. It may not load.`,
          }
        : { text: world.version, tone: "neutral" },
    );
  }
  if (world.hardcore) {
    chips.push({ text: t`Hardcore`, tone: "destructive" });
  } else if (world.mode) {
    chips.push({ text: i18n._(MODE_LABELS[world.mode]), tone: "neutral" });
  }
  if (world.cheats) {
    chips.push({
      text: t({ message: "Cheats", comment: "Tag of a world with cheats on" }),
      tone: "neutral",
    });
  }
  return chips;
}

function Chips({ chips }: { chips: Chip[] }) {
  return (
    <div className="flex h-5 min-w-0 flex-wrap items-center gap-x-1.5 gap-y-2 overflow-hidden">
      {chips.map((chip) =>
        chip.hint ? (
          <Hint key={chip.text} text={chip.hint} side="bottom">
            <Pill tabIndex={0} tone={chip.tone}>
              {chip.text}
            </Pill>
          </Hint>
        ) : (
          <Pill key={chip.text} tone={chip.tone}>
            {chip.text}
          </Pill>
        ),
      )}
    </div>
  );
}

export function WorldItem({
  world,
  instance,
  saves,
  backups,
  now,
  minecraft,
  playLabel,
  playReason,
  changeReason,
  copied,
  onPlay,
  onShowBackups,
  onRename,
  onCopySeed,
  onDelete,
}: {
  world: WorldRow;
  instance: string;
  saves: Saves;
  backups: Backup[];
  now: Date;
  minecraft: string | null;
  playLabel: string;
  playReason: string | null;
  changeReason: string | null;
  copied: boolean;
  onPlay: () => void;
  onShowBackups: () => void;
  onRename: () => void;
  onCopySeed: () => void;
  onDelete: () => void;
}) {
  const work = saves.working[worldKey(world.folder)];
  const newest = newestBackupOf(backups, world.folder);
  const count = backups.filter(
    (backup) => backup.folder === world.folder,
  ).length;
  const size = saves.sizes?.[world.folder];
  const played = playedLine(world.playedSeconds);
  const worldName = world.name;
  return (
    <SaveRow rowKey={world.folder}>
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
            : t`Not played yet`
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
            t`No backup`
          )
        }
        bottomClassName={!work && !newest ? "text-muted-foreground/60" : ""}
      />
      <div className="flex items-center justify-end gap-1">
        {world.inGame ? (
          <span className="flex w-24 justify-center">
            <Pill tone="success">
              <span className="bg-success size-1.5 rounded-full" />
              {t({
                message: "In game",
                comment: "Tag of the world the running game has open",
              })}
            </Pill>
          </span>
        ) : (
          <RowButton
            label={playLabel}
            ariaLabel={t({
              message: `${playLabel} ${worldName}`,
              comment:
                "Accessible name of a world's button: the button's label (Play, Install, Update), then the world's name",
            })}
            reason={playReason}
            onClick={onPlay}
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
            {t`Back up`}
          </DropdownMenuItem>
          <DropdownMenuItem onSelect={onShowBackups}>
            <History />
            {t`Backups`}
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
            {t`Duplicate`}
          </DropdownMenuItem>
          <DropdownMenuItem
            disabled={changeReason !== null || world.damaged}
            onSelect={onRename}
          >
            <Pencil />
            {t`Rename`}
          </DropdownMenuItem>
          <DropdownMenuItem
            disabled={!world.seed}
            onSelect={(event) => {
              event.preventDefault();
              onCopySeed();
            }}
          >
            {copied ? <Check className="text-success" /> : <Sprout />}
            {copied ? t`Seed copied` : t`Copy seed`}
          </DropdownMenuItem>
          <DropdownMenuItem onSelect={() => saves.openWorld(world.folder)}>
            <FolderOpen />
            {t({
              message: "Files",
              comment: "Menu item: opens the world's folder",
            })}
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
            {t`Create shortcut`}
          </DropdownMenuItem>
          <DropdownMenuSeparator />
          <DropdownMenuItem
            variant="destructive"
            disabled={changeReason !== null}
            onSelect={onDelete}
          >
            <Trash2 />
            {t`Delete`}
          </DropdownMenuItem>
        </RowMenu>
      </div>
    </SaveRow>
  );
}
