import { plural, t } from "@lingui/core/macro";
import { Plural, Trans } from "@lingui/react/macro";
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

function NeededBy({ names }: { names: string[] }) {
  const [first, second, third, fourth] = names;
  switch (names.length) {
    case 1:
      return (
        <Trans>
          <span className="font-semibold">{first}</span> requires it and may
          stop working without it.
        </Trans>
      );
    case 2:
      return (
        <Trans>
          <span className="font-semibold">
            {first} and {second}
          </span>{" "}
          require it and may stop working without it.
        </Trans>
      );
    case 3:
      return (
        <Trans>
          <span className="font-semibold">
            {first}, {second} and {third}
          </span>{" "}
          require it and may stop working without it.
        </Trans>
      );
    case NAMED_AT_MOST + 1:
      return (
        <Trans>
          <span className="font-semibold">
            {first}, {second}, {third} and {fourth}
          </span>{" "}
          require it and may stop working without it.
        </Trans>
      );
    default: {
      const more = names.length - NAMED_AT_MOST;
      return (
        <Trans>
          <span className="font-semibold">
            <Plural
              value={more}
              one={`${first}, ${second}, ${third} and # more`}
              other={`${first}, ${second}, ${third} and # more`}
            />
          </span>{" "}
          require it and may stop working without it.
        </Trans>
      );
    }
  }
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
  const fileName = item.name;
  const requiring = plan.neededBy.map(titleOf);
  const unused = plan.onlyNeeded.length;

  return (
    <ConfirmDialog
      open={deletion !== null}
      title={t`Delete ${name}?`}
      description={t`${fileName} will be permanently deleted.`}
      confirmLabel={t`Delete`}
      tone="destructive"
      onClose={onCancel}
      onConfirm={onConfirm}
    >
      {requiring.length > 0 && (
        <Note tone="primary" className="items-start">
          <TriangleAlert className="text-primary mt-px size-[18px] shrink-0" />
          <p>
            <NeededBy names={requiring} />
          </p>
        </Note>
      )}
      {unused > 0 && (
        <div className="flex flex-col gap-0.5">
          <p className="text-muted-foreground mb-1.5 text-[13px]">
            {plural(unused, {
              one: "Also delete this unused dependency?",
              other: "Also delete these unused dependencies?",
            })}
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
