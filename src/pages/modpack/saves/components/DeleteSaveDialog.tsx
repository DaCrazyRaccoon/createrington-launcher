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

export interface SaveDeletion {
  title: string;
  description: string;
  confirm: () => void;
}

interface DeleteSaveDialogProps {
  deletion: SaveDeletion | null;
  onClose: () => void;
}

export function DeleteSaveDialog({ deletion, onClose }: DeleteSaveDialogProps) {
  const [shown, setShown] = useState(deletion);
  if (deletion !== null && deletion !== shown) setShown(deletion);

  return (
    <AlertDialog
      open={deletion !== null}
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
    >
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>{shown?.title}</AlertDialogTitle>
          <AlertDialogDescription>{shown?.description}</AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel>Cancel</AlertDialogCancel>
          <AlertDialogAction
            variant="destructive"
            onClick={() => shown?.confirm()}
          >
            Delete
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
