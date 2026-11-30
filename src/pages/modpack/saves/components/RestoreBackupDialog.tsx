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
  label: string;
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
  const made = (shown?.label ?? "").replace(/^(Today|Yesterday)/, (day) =>
    day.toLowerCase(),
  );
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
          <AlertDialogTitle>Restore {name}?</AlertDialogTitle>
          <AlertDialogDescription>
            {world
              ? `The backup is from ${made}. Restore it as a copy, or replace ${world.name}. Replacing moves the current world to the recycle bin.`
              : `The backup is from ${made}. It is restored as a new world.`}
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel>Cancel</AlertDialogCancel>
          {world && (
            <AlertDialogAction
              tone="destructive"
              onClick={() => restore("replace")}
            >
              Replace
            </AlertDialogAction>
          )}
          <AlertDialogAction onClick={() => restore("copy")}>
            {world ? "Restore copy" : "Restore"}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
