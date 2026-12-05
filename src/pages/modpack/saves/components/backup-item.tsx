import { i18n } from "@lingui/core";
import { msg, t } from "@lingui/core/macro";
import {
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
} from "@createrington/ui";
import { FolderOpen, Trash2 } from "lucide-react";
import { backupKey, type Saves } from "@/pages/modpack/saves/hooks/use-saves";
import { sizeLabel, whenInSentence, whenLabel } from "@/lib/format";
import type { Backup, WorldRow } from "@/lib/saves";
import { Hint } from "@/components/ui/hint";
import { Pill } from "@/components/ui/pill";
import type { Restoring } from "@/pages/modpack/saves/components/restore-backup-dialog";
import {
  CHANGING_HINT,
  CutOffName,
  RowButton,
  RowMenu,
  SaveRow,
  TwoLines,
  WorldIcon,
  Working,
} from "@/pages/modpack/saves/components/save-row";

const NO_WORLD_HINT = msg`No world in this zip`;
const AUTOMATIC_HINT = msg`Created when the game closed`;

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
  const madeAt = new Date(backup.madeAt * 1000);
  const made = whenLabel(madeAt, now);
  const folder = backup.folder;
  const reason =
    folder === null ? i18n._(NO_WORLD_HINT) : (changeReason ?? null);
  return (
    <SaveRow rowKey={backup.file}>
      <WorldIcon url={world?.iconUrl ?? null} />
      <div className="flex min-w-0 flex-col gap-0.5">
        <CutOffName name={name} />
        <span className="flex h-5 min-w-0 items-center gap-1.5">
          {backup.automatic && (
            <Hint text={i18n._(AUTOMATIC_HINT)} side="bottom">
              <Pill tabIndex={0} tone="neutral">
                {t({
                  message: "Automatic",
                  context: "Backup tag",
                  comment: "Tag of a backup the launcher made by itself",
                })}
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
          ) : folder === null ? (
            t`Not a world`
          ) : world ? (
            t`Folder: ${folder}`
          ) : (
            t`World deleted`
          )
        }
      />
      <TwoLines top={sizeLabel(backup.bytes)} bottom={null} />
      <div className="flex items-center justify-end gap-1">
        <RowButton
          label={t`Restore`}
          ariaLabel={t`Restore ${name}`}
          reason={reason}
          onClick={() =>
            onRestore({ backup, when: whenInSentence(madeAt, now), world })
          }
        />
        <RowMenu name={backup.file}>
          <DropdownMenuItem onSelect={() => saves.revealBackup(backup.file)}>
            <FolderOpen />
            {t`Show in folder`}
          </DropdownMenuItem>
          <DropdownMenuSeparator />
          {changing && (
            <DropdownMenuLabel className="text-muted-foreground text-xs font-normal">
              {i18n._(CHANGING_HINT)}
            </DropdownMenuLabel>
          )}
          <DropdownMenuItem
            variant="destructive"
            disabled={changing}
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
