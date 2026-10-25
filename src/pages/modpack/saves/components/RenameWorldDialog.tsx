import { useState } from "react";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  Input,
} from "@createrington/ui";
import { AlertDialogContent } from "@/components/ui/dialog";
import { isValidWorldName, MAX_WORLD_NAME, type WorldRow } from "@/lib/saves";

interface RenameWorldDialogProps {
  world: WorldRow | null;
  onClose: () => void;
  onRename: (folder: string, name: string) => void;
}

export function RenameWorldDialog({
  world,
  onClose,
  onRename,
}: RenameWorldDialogProps) {
  const [shown, setShown] = useState(world);
  const [name, setName] = useState(world?.name ?? "");
  if (world !== null && world !== shown) {
    setShown(world);
    setName(world.name);
  }
  const savable =
    shown !== null && isValidWorldName(name) && name.trim() !== shown.name;

  function save() {
    if (!shown || !savable) return;
    onRename(shown.folder, name.trim());
    onClose();
  }

  return (
    <AlertDialog
      open={world !== null}
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
    >
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>Rename {shown?.name}</AlertDialogTitle>
          <AlertDialogDescription>
            The name shows in the game&apos;s world list. The folder stays{" "}
            {shown?.folder}.
          </AlertDialogDescription>
        </AlertDialogHeader>
        <Input
          value={name}
          aria-label="World name"
          autoFocus
          onChange={(event) => setName(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter") {
              event.preventDefault();
              save();
            }
          }}
        />
        <p className="text-muted-foreground -mt-2 text-xs tabular-nums">
          {[...name.trim()].length} of {MAX_WORLD_NAME} characters
        </p>
        <AlertDialogFooter>
          <AlertDialogCancel>Cancel</AlertDialogCancel>
          <AlertDialogAction
            disabled={!savable}
            onClick={(event) => {
              event.preventDefault();
              save();
            }}
          >
            Rename
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
