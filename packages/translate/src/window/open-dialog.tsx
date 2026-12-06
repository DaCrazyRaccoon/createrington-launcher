import { Button } from "@createrington/ui";
import { FileMinus, FilePlus, Replace, TriangleAlert } from "lucide-react";
import { isRefused, type FileRead, type Refused, type Taking } from "../open";
import { numberLabel } from "../wording";
import { DialogLine, WindowDialog } from "./dialog";
import { useLastShown } from "./use-last-shown";

/** A picked file before it is taken in: what it holds and what taking it does, or why it is not taken. */
export type Picked = Refused | (FileRead & { taking: Taking });

interface OpenDialogProps {
  picked: Picked | null;
  onTake: (taking: Taking) => void;
  onClose: () => void;
}

const counted = (count: number, one: string, other: string) =>
  `${numberLabel(count)} ${count === 1 ? one : other}`;

function Lines({ unknown, taking }: FileRead & { taking: Taking }) {
  const { fresh, replaced, faulty } = taking;
  return (
    <>
      {fresh > 0 && (
        <DialogLine>
          <FilePlus className="text-muted-foreground" />
          {counted(fresh, "is new here.", "are new here.")}
        </DialogLine>
      )}
      {replaced > 0 && (
        <DialogLine>
          <Replace className="text-muted-foreground" />
          {counted(
            replaced,
            "replaces what you typed here.",
            "replace what you typed here.",
          )}
        </DialogLine>
      )}
      {fresh + replaced === 0 && (
        <DialogLine>
          <FilePlus className="text-muted-foreground" />
          Nothing in it differs from what is here.
        </DialogLine>
      )}
      {unknown > 0 && (
        <DialogLine>
          <FileMinus className="text-muted-foreground" />
          {counted(
            unknown,
            "belongs to a text this build does not have and is left out.",
            "belong to texts this build does not have and are left out.",
          )}
        </DialogLine>
      )}
      {faulty > 0 && (
        <DialogLine>
          <TriangleAlert className="text-destructive" />
          {counted(
            faulty,
            "has a problem and comes in marked red.",
            "have a problem and come in marked red.",
          )}
        </DialogLine>
      )}
    </>
  );
}

function titleOf(picked: Picked, takes: boolean): string {
  if (isRefused(picked)) return `${picked.name} was not opened`;
  return takes ? `Open ${picked.name}?` : `${picked.name} has nothing new`;
}

export function OpenDialog({ picked, onTake, onClose }: OpenDialogProps) {
  const shown = useLastShown(picked);
  if (shown === null) return null;
  const read = isRefused(shown) ? null : shown;
  const taking = read && read.taking.changed.length > 0 ? read.taking : null;

  return (
    <WindowDialog
      open={picked !== null}
      title={titleOf(shown, taking !== null)}
      description={
        isRefused(shown)
          ? shown.reason
          : `${shown.name} holds ${counted(shown.held, "translation", "translations")}.`
      }
      buttons={
        <>
          <Button
            variant={taking ? "ghost" : "outline"}
            size="sm"
            onClick={onClose}
          >
            {taking ? "Cancel" : "OK"}
          </Button>
          {taking && (
            <Button size="sm" onClick={() => onTake(taking)}>
              Open
            </Button>
          )}
        </>
      }
      onClose={onClose}
    >
      {read && <Lines {...read} />}
    </WindowDialog>
  );
}
