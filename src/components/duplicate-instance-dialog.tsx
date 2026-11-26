import { useState } from "react";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  Checkbox,
  Input,
  Skeleton,
} from "@createrington/ui";
import { useLastShown } from "@/hooks/use-last-shown";
import { useLoaded } from "@/hooks/use-loaded";
import { hasKind } from "@/lib/failure";
import { sizeLabel } from "@/lib/format";
import { duplicateInstance, getDuplicateOffer } from "@/lib/instances";
import { Field } from "@/components/filter-fields";
import { showFailure, showSaved } from "@/components/toasts/show";
import { AlertDialogContent } from "@/components/ui/dialog";
import { RowLabel } from "@/components/ui/row";

export interface Duplicated {
  id: string;
  name: string;
}

interface DuplicateInstanceDialogProps {
  instance: Duplicated | null;
  onClose: () => void;
}

const WORLDS = "Worlds";

function duplicate(instance: string, name: string, worlds: boolean) {
  duplicateInstance(instance, name, worlds)
    .then((copy) => showSaved("Instance duplicated", copy.name))
    .catch((error: unknown) => {
      if (!hasKind(error, "cancelled")) showFailure(error);
    });
}

function DuplicateInstance({
  instance,
  onClose,
}: {
  instance: Duplicated;
  onClose: () => void;
}) {
  const { value: offer, failed } = useLoaded(() =>
    getDuplicateOffer(instance.id),
  );
  const [typed, setTyped] = useState<string | null>(null);
  const [worlds, setWorlds] = useState(true);
  const name = typed ?? offer?.name ?? "";
  const none = offer?.worldsSize === 0;

  function start() {
    duplicate(instance.id, name.trim(), worlds && !none);
    onClose();
  }

  return (
    <>
      <AlertDialogHeader>
        <AlertDialogTitle>Duplicate {instance.name}</AlertDialogTitle>
        <AlertDialogDescription>
          The copy is an instance of its own with the same mods, config and
          options. Nothing is downloaded again.
        </AlertDialogDescription>
      </AlertDialogHeader>
      <Field label="Name">
        <Input
          value={name}
          aria-label="Instance name"
          className="h-8"
          autoFocus
          onChange={(event) => setTyped(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter") {
              event.preventDefault();
              start();
            }
          }}
        />
      </Field>
      <RowLabel
        disabled={none}
        className="border-border grid h-[50px] grid-cols-[1rem_minmax(0,1fr)_auto] gap-x-3 border pr-3 pl-3"
      >
        <Checkbox
          checked={worlds && !none}
          disabled={none}
          aria-label={WORLDS}
          onCheckedChange={(on) => setWorlds(on === true)}
        />
        <span className="flex min-w-0 flex-col gap-px">
          <span className="truncate leading-[18px] font-medium">{WORLDS}</span>
          <span className="text-muted-foreground truncate text-xs leading-4">
            {none ? "This instance has none" : "With their backups"}
          </span>
        </span>
        <span className="text-muted-foreground text-right text-[13px] whitespace-nowrap tabular-nums">
          {offer
            ? !none && sizeLabel(offer.worldsSize)
            : !failed && <Skeleton className="ml-auto h-3.5 w-11" />}
        </span>
      </RowLabel>
      <AlertDialogFooter>
        <AlertDialogCancel>Cancel</AlertDialogCancel>
        <AlertDialogAction
          onClick={(event) => {
            event.preventDefault();
            start();
          }}
        >
          Duplicate
        </AlertDialogAction>
      </AlertDialogFooter>
    </>
  );
}

export function DuplicateInstanceDialog({
  instance,
  onClose,
}: DuplicateInstanceDialogProps) {
  const shown = useLastShown(instance);

  return (
    <AlertDialog
      open={instance !== null}
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
    >
      <AlertDialogContent>
        {shown && (
          <DuplicateInstance
            key={shown.id}
            instance={shown}
            onClose={onClose}
          />
        )}
      </AlertDialogContent>
    </AlertDialog>
  );
}
