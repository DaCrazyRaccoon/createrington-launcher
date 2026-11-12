import { Button } from "@createrington/ui";
import { FolderOpen, LoaderCircle, Save, Trash2 } from "lucide-react";
import { CloseButton } from "@/components/ui/close-button";

interface ViewerHeaderProps {
  name: string;
  meta: string | null;
  position: number;
  count: number;
  modified: string | null;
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
  modified,
  swapping,
  busy,
  onDiscard,
  onSave,
  onReveal,
  onDelete,
  onClose,
}: ViewerHeaderProps) {
  return (
    <div className="flex h-13 shrink-0 items-center gap-3 pr-3 pl-6">
      <div className="flex min-w-0 flex-1 flex-col">
        <span className="truncate text-sm font-semibold">{name}</span>
        <span className="text-muted-foreground truncate text-xs tabular-nums">
          {meta ? `${meta} · ` : ""}
          {position} of {count}
        </span>
      </div>
      {modified !== null && (
        <>
          <span className="text-muted-foreground flex items-center gap-1.5 text-xs tabular-nums">
            {swapping && <LoaderCircle className="size-3.5 animate-spin" />}
            {modified}
          </span>
          <Button
            variant="outline"
            tone="destructive"
            size="sm"
            onClick={onDiscard}
          >
            Discard
          </Button>
          <Button size="sm" onClick={onSave}>
            <Save />
            Save
          </Button>
          <span className="bg-border mx-0.5 h-4 w-px" />
        </>
      )}
      <Button
        variant="outline"
        size="sm"
        aria-label="Show the file in its folder"
        onClick={onReveal}
      >
        <FolderOpen />
        Files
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
        Delete
      </Button>
      <span className="bg-border mx-0.5 h-4 w-px" />
      <CloseButton label="Close" className="mx-2" onClick={onClose} />
    </div>
  );
}
