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
} from "@createrington/ui";
import { AlertDialogContent } from "./dialog";
import { TriangleAlert } from "lucide-react";
import type { Deletion } from "../hooks/use-content-actions";
import { displayName, type ContentItem } from "../lib/contents";

const NAMED_AT_MOST = 3;

interface DeleteContentDialogProps {
  deletion: Deletion | null;
  itemAt: (path: string) => ContentItem | undefined;
  onToggle: (path: string) => void;
  onCancel: () => void;
  onConfirm: () => void;
}

function fileNameOf(path: string): string {
  return path.slice(path.lastIndexOf("/") + 1);
}

function listed(names: string[]): string {
  if (names.length <= 1) return names.join("");
  return `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}`;
}

export function DeleteContentDialog({
  deletion,
  itemAt,
  onToggle,
  onCancel,
  onConfirm,
}: DeleteContentDialogProps) {
  const [last, setLast] = useState(deletion);
  if (deletion && deletion !== last) setLast(deletion);
  const shown = deletion ?? last;
  if (!shown) return null;

  const { item, plan, chosen } = shown;
  const name = displayName(item);
  const titleOf = (path: string) => {
    const found = itemAt(path);
    return found ? displayName(found) : fileNameOf(path);
  };
  const requiring = plan.neededBy.map(titleOf);
  const neededBy =
    requiring.length > NAMED_AT_MOST + 1
      ? [
          ...requiring.slice(0, NAMED_AT_MOST),
          `${requiring.length - NAMED_AT_MOST} more`,
        ]
      : requiring;
  const several = plan.onlyNeeded.length > 1;

  return (
    <AlertDialog
      open={deletion !== null}
      onOpenChange={(open) => !open && onCancel()}
    >
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>Delete {name}?</AlertDialogTitle>
          <AlertDialogDescription>
            This deletes {item.name} from the modpack.
            {item.folder === "mods" && " Its settings in the game folder stay."}
          </AlertDialogDescription>
        </AlertDialogHeader>
        {neededBy.length > 0 && (
          <div className="border-primary/35 bg-primary/8 flex items-start gap-2.5 rounded-lg border px-3 py-2.5 text-[13px]">
            <TriangleAlert className="text-primary mt-px size-[18px] shrink-0" />
            <p>
              <span className="font-semibold">{listed(neededBy)}</span>{" "}
              {neededBy.length > 1 ? "require" : "requires"} it and may stop
              working without it.
            </p>
          </div>
        )}
        {plan.onlyNeeded.length > 0 && (
          <div className="flex flex-col gap-0.5">
            <p className="text-muted-foreground mb-1.5 text-[13px]">
              Only {name} needed {several ? "these" : "this"}. Delete{" "}
              {several ? "them" : "it"} too?
            </p>
            {plan.onlyNeeded.map((path) => (
              <label
                key={path}
                className="hover:bg-accent/50 flex h-9 cursor-pointer items-center gap-2.5 rounded-md px-2"
              >
                <Checkbox
                  checked={chosen.has(path)}
                  onCheckedChange={() => onToggle(path)}
                />
                <span className="shrink-0">{titleOf(path)}</span>
                <span className="text-muted-foreground min-w-0 truncate text-xs">
                  {itemAt(path)?.name ?? fileNameOf(path)}
                </span>
              </label>
            ))}
          </div>
        )}
        <AlertDialogFooter>
          <AlertDialogCancel>Cancel</AlertDialogCancel>
          <AlertDialogAction variant="destructive" onClick={onConfirm}>
            Delete
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
