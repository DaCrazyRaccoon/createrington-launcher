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

export interface StopTarget {
  id: string;
  name: string;
}

interface StopGameDialogProps {
  target: StopTarget | null;
  onClose: () => void;
  onConfirm: (id: string) => void;
}

export function StopGameDialog({
  target,
  onClose,
  onConfirm,
}: StopGameDialogProps) {
  const [shown, setShown] = useState(target);
  if (target !== null && target !== shown) setShown(target);

  return (
    <AlertDialog
      open={target !== null}
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
    >
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>Stop {shown?.name}?</AlertDialogTitle>
          <AlertDialogDescription>
            The game is ended at once. Anything not saved since the last
            autosave is lost.
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel>Cancel</AlertDialogCancel>
          <AlertDialogAction
            variant="destructive"
            onClick={() => {
              if (shown) onConfirm(shown.id);
            }}
          >
            Stop
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
