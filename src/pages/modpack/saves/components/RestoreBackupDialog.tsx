import { useState } from "react";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@createrington/ui";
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
  const [shown, setShown] = useState(restoring);
  if (restoring !== null && restoring !== shown) setShown(restoring);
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
              ? `The backup is from ${made}. As a copy it becomes a world of its own next to ${world.name}. Replace puts it in place of ${world.name}, which goes to the recycle bin as it is now.`
              : `The backup is from ${made}. It comes back as a world of its own.`}
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel>Cancel</AlertDialogCancel>
          {world && (
            <AlertDialogAction
              variant="destructive"
              onClick={() => restore("replace")}
            >
              Replace
            </AlertDialogAction>
          )}
          <AlertDialogAction onClick={() => restore("copy")}>
            {world ? "Restore as a copy" : "Restore"}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
