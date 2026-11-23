import { useEffect, useState } from "react";
import { Button, cn } from "@createrington/ui";
import {
  Check,
  ChevronLeft,
  ChevronRight,
  Copy,
  FolderOpen,
  Trash2,
} from "lucide-react";
import type { ScreenshotRow } from "@/lib/screenshots";
import { CloseButton } from "@/components/ui/close-button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { IconButton } from "@/components/ui/icon-button";
import { ViewerShell } from "@/components/viewer-shell";

interface ScreenshotViewerProps {
  screenshot: ScreenshotRow;
  label: string;
  position: number;
  count: number;
  onStep: (to: number) => void;
  onClose: () => void;
  onCopy: () => Promise<boolean>;
  onDelete: () => Promise<boolean>;
  onReveal: () => void;
}

const COPIED_MS = 1500;
const STEP_BUTTON = "w-12 [&_svg]:size-7";

export function ScreenshotViewer({
  screenshot,
  label,
  position,
  count,
  onStep,
  onClose,
  onCopy,
  onDelete,
  onReveal,
}: ScreenshotViewerProps) {
  const [copiedOf, setCopiedOf] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [confirming, setConfirming] = useState(false);
  const hasPrevious = position > 1;
  const hasNext = position < count;
  const copied = copiedOf === screenshot.name;

  useEffect(() => {
    if (copiedOf === null) return;
    const timer = setTimeout(() => setCopiedOf(null), COPIED_MS);
    return () => clearTimeout(timer);
  }, [copiedOf]);

  async function copy() {
    if (busy) return;
    const { name } = screenshot;
    setBusy(true);
    const done = await onCopy();
    setBusy(false);
    if (done) setCopiedOf(name);
  }

  async function remove() {
    if (busy) return;
    setBusy(true);
    await onDelete();
    setBusy(false);
  }

  return (
    <ViewerShell
      label={`Screenshot from ${label}`}
      previous={hasPrevious ? () => onStep(position - 2) : null}
      next={hasNext ? () => onStep(position) : null}
      onClose={onClose}
      layered={confirming}
    >
      <div className="flex h-13 shrink-0 items-center gap-3 pr-3 pl-6">
        <div className="flex min-w-0 flex-1 flex-col">
          <span className="truncate text-sm font-semibold">{label}</span>
          <span className="text-muted-foreground truncate text-xs tabular-nums">
            {screenshot.name} · {position} of {count}
          </span>
        </div>
        <Button
          variant="outline"
          size="sm"
          className="w-26"
          aria-disabled={busy || undefined}
          onClick={copy}
        >
          {copied ? <Check className="text-success" /> : <Copy />}
          {copied ? "Copied" : "Copy"}
        </Button>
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
            if (!busy) setConfirming(true);
          }}
        >
          <Trash2 />
          Delete
        </Button>
        <span className="bg-border mx-0.5 h-4 w-px" />
        <CloseButton label="Close" className="mx-2" onClick={onClose} />
      </div>
      <div className="flex min-h-0 flex-1 items-stretch px-2 pb-4">
        <IconButton
          label="Previous screenshot"
          className={STEP_BUTTON}
          disabled={!hasPrevious}
          onClick={() => onStep(position - 2)}
        >
          <ChevronLeft />
        </IconButton>
        <div className="flex min-h-0 min-w-0 flex-1 items-center justify-center px-2">
          <img
            key={screenshot.name}
            src={screenshot.url}
            alt={`Screenshot from ${label}`}
            draggable={false}
            className={cn(
              "ring-edge max-h-full max-w-full rounded-md ring-1",
              busy && "opacity-60",
            )}
          />
        </div>
        <IconButton
          label="Next screenshot"
          className={STEP_BUTTON}
          disabled={!hasNext}
          onClick={() => onStep(position)}
        >
          <ChevronRight />
        </IconButton>
      </div>
      <ConfirmDialog
        open={confirming}
        title="Delete this screenshot?"
        description={`${screenshot.name} goes to the recycle bin.`}
        confirmLabel="Delete"
        tone="destructive"
        onClose={() => setConfirming(false)}
        onConfirm={() => void remove()}
      />
    </ViewerShell>
  );
}
