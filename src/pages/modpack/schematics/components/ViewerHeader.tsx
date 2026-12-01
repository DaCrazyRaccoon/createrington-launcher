import { t } from "@lingui/core/macro";
import { Button, Spinner } from "@createrington/ui";
import { FolderOpen, Save, Trash2 } from "lucide-react";
import { CloseButton } from "@/components/ui/close-button";

interface ViewerHeaderProps {
  name: string;
  meta: string | null;
  position: number;
  count: number;
  edited: string | null;
  swapping: boolean;
  busy: boolean;
  onDiscard: () => void;
  onSave: () => void;
  onReveal: () => void;
  onDelete: () => void;
  onClose: () => void;
}

export function ViewerHeader({
  name,
  meta,
  position,
  count,
  edited,
  swapping,
  busy,
  onDiscard,
  onSave,
  onReveal,
  onDelete,
  onClose,
}: ViewerHeaderProps) {
  const line =
    meta !== null
      ? t`${meta} · ${position} of ${count}`
      : t`${position} of ${count}`;
  return (
    <div className="flex h-13 shrink-0 items-center gap-3 pr-3 pl-6">
      <div className="flex min-w-0 flex-1 flex-col">
        <span className="truncate text-sm font-semibold">{name}</span>
        <span className="text-muted-foreground truncate text-xs tabular-nums">
          {line}
        </span>
      </div>
      {edited !== null && (
        <>
          <span className="text-muted-foreground flex items-center gap-1.5 text-xs tabular-nums">
            {swapping && <Spinner className="size-3.5" />}
            {edited}
          </span>
          <Button
            variant="outline"
            tone="destructive"
            size="sm"
            onClick={onDiscard}
          >
            {t`Discard`}
          </Button>
          <Button size="sm" onClick={onSave}>
            <Save />
            {t`Save`}
          </Button>
          <span className="bg-border mx-0.5 h-4 w-px" />
        </>
      )}
      <Button
        variant="outline"
        size="sm"
        aria-label={t`Show in folder`}
        onClick={onReveal}
      >
        <FolderOpen />
        {t`Files`}
      </Button>
      <Button
        variant="outline"
        tone="destructive"
        size="sm"
        aria-disabled={busy || undefined}
        onClick={() => {
          if (!busy) onDelete();
        }}
      >
        <Trash2 />
        {t`Delete`}
      </Button>
      <span className="bg-border mx-0.5 h-4 w-px" />
      <CloseButton label={t`Close`} className="mx-2" onClick={onClose} />
    </div>
  );
}
