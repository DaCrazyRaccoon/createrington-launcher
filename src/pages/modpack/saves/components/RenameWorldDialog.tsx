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
import { useLastShown } from "@/hooks/use-last-shown";
import { AlertDialogContent } from "@/components/ui/dialog";
import { isValidWorldName, MAX_WORLD_NAME, type WorldRow } from "@/lib/saves";

interface RenameWorldDialogProps {
  world: WorldRow | null;
  onClose: () => void;
  onRename: (folder: string, name: string) => void;
}

interface RenameWorldProps {
  world: WorldRow;
  onClose: () => void;
  onRename: (folder: string, name: string) => void;
}

function RenameWorld({ world, onClose, onRename }: RenameWorldProps) {
  const [name, setName] = useState(world.name);
  const savable = isValidWorldName(name) && name.trim() !== world.name;

  function save() {
    if (!savable) return;
    onRename(world.folder, name.trim());
    onClose();
  }

  return (
    <>
      <AlertDialogHeader>
        <AlertDialogTitle>Rename {world.name}</AlertDialogTitle>
        <AlertDialogDescription>
          The name shows in the game&apos;s world list. The folder stays{" "}
          {world.folder}.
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
    </>
  );
}

export function RenameWorldDialog({
  world,
  onClose,
  onRename,
}: RenameWorldDialogProps) {
  const shown = useLastShown(world);

  return (
    <AlertDialog
      open={world !== null}
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
    >
      <AlertDialogContent>
        {shown && (
          <RenameWorld
            key={shown.folder}
            world={shown}
            onClose={onClose}
            onRename={onRename}
          />
        )}
      </AlertDialogContent>
    </AlertDialog>
  );
}
