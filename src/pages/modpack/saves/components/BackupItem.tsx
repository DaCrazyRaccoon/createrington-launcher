import {
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
} from "@createrington/ui";
import { FolderOpen, Trash2 } from "lucide-react";
import { backupKey, type Saves } from "@/pages/modpack/saves/hooks/use-saves";
import { sizeLabel } from "@/lib/format";
import type { Backup, WorldRow } from "@/lib/saves";
import { whenLabel } from "@/lib/when";
import { Hint } from "@/components/ui/hint";
import { Pill } from "@/components/ui/pill";
import type { Restoring } from "@/pages/modpack/saves/components/RestoreBackupDialog";
import {
  CHANGING_HINT,
  CutOffName,
  RowButton,
  RowMenu,
  SaveRow,
  TwoLines,
  WorldIcon,
  Working,
} from "@/pages/modpack/saves/components/SaveRow";

const NO_WORLD_HINT = "This zip holds no world";
const AUTOMATIC_HINT = "Made by the launcher when the game closed";

export function BackupItem({
  backup,
  world,
  saves,
  now,
  changeReason,
  changing,
  onRestore,
  onDelete,
}: {
  backup: Backup;
  world: WorldRow | null;
  saves: Saves;
  now: Date;
  changeReason: string | null;
  changing: boolean;
  onRestore: (restoring: Restoring) => void;
  onDelete: () => void;
}) {
  const name =
    backup.name ?? backup.folder ?? backup.file.replace(/\.zip$/i, "");
  const work = saves.working[backupKey(backup.file)];
  const made = whenLabel(new Date(backup.madeAt * 1000), now);
  const reason =
    backup.folder === null ? NO_WORLD_HINT : (changeReason ?? null);
  return (
    <SaveRow rowKey={backup.file}>
      <WorldIcon url={world?.iconUrl ?? null} />
      <div className="flex min-w-0 flex-col gap-0.5">
        <CutOffName name={name} />
        <span className="flex h-5 min-w-0 items-center gap-1.5">
          {backup.automatic && (
            <Hint text={AUTOMATIC_HINT} side="bottom">
              <Pill tabIndex={0} tone="neutral">
                Automatic
              </Pill>
            </Hint>
          )}
          <span className="text-muted-foreground min-w-0 truncate text-xs">
            {backup.file}
          </span>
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
          onClick={() => onRestore({ backup, label: made, world })}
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
            onSelect={onDelete}
          >
            <Trash2 />
            Delete
          </DropdownMenuItem>
        </RowMenu>
      </div>
    </SaveRow>
  );
}
