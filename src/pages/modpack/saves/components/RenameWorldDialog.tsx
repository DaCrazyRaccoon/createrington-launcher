import { plural, t } from "@lingui/core/macro";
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
  const worldName = world.name;
  const folder = world.folder;
  const length = [...name.trim()].length;

  function save() {
    if (!savable) return;
    onRename(world.folder, name.trim());
    onClose();
  }

  return (
    <>
      <AlertDialogHeader>
        <AlertDialogTitle>{t`Rename ${worldName}`}</AlertDialogTitle>
        <AlertDialogDescription>
          {t`Changes the name in the game. The folder stays ${folder}.`}
        </AlertDialogDescription>
      </AlertDialogHeader>
      <Input
        value={name}
        aria-label={t`World name`}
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
        {plural(MAX_WORLD_NAME, {
          one: `${length} of # character`,
          other: `${length} of # characters`,
        })}
      </p>
      <AlertDialogFooter>
        <AlertDialogCancel>{t`Cancel`}</AlertDialogCancel>
        <AlertDialogAction
          disabled={!savable}
          onClick={(event) => {
            event.preventDefault();
            save();
          }}
        >
          {t`Rename`}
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
