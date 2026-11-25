import { Checkbox } from "@createrington/ui";
import { useLastShown } from "@/hooks/use-last-shown";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { Note } from "@/components/ui/note";
import { RowLabel } from "@/components/ui/row";
import { TriangleAlert } from "lucide-react";
import type { Deletion } from "@/pages/modpack/contents/hooks/use-content-actions";
import { displayName, type ContentRow } from "@/lib/contents";

const NAMED_AT_MOST = 3;

interface DeleteContentDialogProps {
  deletion: Deletion | null;
  itemAt: (path: string) => ContentRow | undefined;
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
  const shown = useLastShown(deletion);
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
    <ConfirmDialog
      open={deletion !== null}
      title={`Delete ${name}?`}
      description={`Are you sure you want to delete ${item.name}?`}
      confirmLabel="Delete"
      tone="destructive"
      onClose={onCancel}
      onConfirm={onConfirm}
    >
      {neededBy.length > 0 && (
        <Note tone="primary" className="items-start">
          <TriangleAlert className="text-primary mt-px size-[18px] shrink-0" />
          <p>
            <span className="font-semibold">{listed(neededBy)}</span>{" "}
            {neededBy.length > 1 ? "require" : "requires"} it and may stop
            working without it.
          </p>
        </Note>
      )}
      {plan.onlyNeeded.length > 0 && (
        <div className="flex flex-col gap-0.5">
          <p className="text-muted-foreground mb-1.5 text-[13px]">
            Only {name} needed {several ? "these" : "this"}. Delete{" "}
            {several ? "them" : "it"} too?
          </p>
          {plan.onlyNeeded.map((path) => (
            <RowLabel key={path} className="h-9 gap-2.5 px-2">
              <Checkbox
                checked={chosen.has(path)}
                onCheckedChange={() => onToggle(path)}
              />
              <span className="shrink-0">{titleOf(path)}</span>
              <span className="text-muted-foreground min-w-0 truncate text-xs">
                {itemAt(path)?.name ?? fileNameOf(path)}
              </span>
            </RowLabel>
          ))}
        </div>
      )}
    </ConfirmDialog>
  );
}
