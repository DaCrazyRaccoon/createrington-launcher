import { t } from "@lingui/core/macro";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@createrington/ui";
import { useLastShown } from "@/hooks/use-last-shown";
import { AlertDialogContent } from "@/components/ui/dialog";
import type { Backup, Restore, WorldRow } from "@/lib/saves";

export interface Restoring {
  backup: Backup;
  when: string;
  world: WorldRow | null;
}

interface RestoreBackupDialogProps {
  restoring: Restoring | null;
  onClose: () => void;
  onRestore: (file: string, how: Restore) => void;
}

export function RestoreBackupDialog({
  restoring,
  onClose,
  onRestore,
}: RestoreBackupDialogProps) {
  const shown = useLastShown(restoring);
  const name = shown?.backup.name ?? shown?.backup.folder ?? "";
  const world = shown?.world ?? null;
  const when = shown?.when ?? "";
  const worldName = world?.name ?? "";
  const restore = (how: Restore) => {
    if (shown) onRestore(shown.backup.file, how);
  };

  return (
    <AlertDialog
      open={restoring !== null}
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
    >
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>{t`Restore ${name}?`}</AlertDialogTitle>
          <AlertDialogDescription>
            {world
              ? t`The backup is from ${when}. Restore it as a copy, or replace ${worldName}. Replacing moves the current world to the recycle bin.`
              : t`The backup is from ${when}. It is restored as a new world.`}
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel>{t`Cancel`}</AlertDialogCancel>
          {world && (
            <AlertDialogAction
              tone="destructive"
              onClick={() => restore("replace")}
            >
              {t({
                message: "Replace",
                comment: "Button: restores a backup in place of its world",
              })}
            </AlertDialogAction>
          )}
          <AlertDialogAction onClick={() => restore("copy")}>
            {world ? t`Restore copy` : t`Restore`}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
