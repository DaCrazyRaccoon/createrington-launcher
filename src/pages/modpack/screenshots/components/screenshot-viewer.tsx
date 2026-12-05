import { t } from "@lingui/core/macro";
import { useState } from "react";
import { Button, cn } from "@createrington/ui";
import {
  Check,
  ChevronLeft,
  ChevronRight,
  Copy,
  FolderOpen,
  Trash2,
} from "lucide-react";
import { useCopied } from "@/hooks/use-copied";
import type { ScreenshotRow } from "@/lib/screenshots";
import { CloseButton } from "@/components/ui/close-button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { IconButton } from "@/components/ui/icon-button";
import { ViewerShell } from "@/components/viewer-shell/viewer-shell";

interface ScreenshotViewerProps {
  screenshot: ScreenshotRow;
  label: string;
  when: string;
  position: number;
  count: number;
  onStep: (to: number) => void;
  onClose: () => void;
  onCopy: () => Promise<boolean>;
  onDelete: () => Promise<boolean>;
  onReveal: () => void;
}

const STEP_BUTTON = "w-12 [&_svg]:size-7";

export function ScreenshotViewer({
  screenshot,
  label,
  when,
  position,
  count,
  onStep,
  onClose,
  onCopy,
  onDelete,
  onReveal,
}: ScreenshotViewerProps) {
  const { copied: copiedOf, flash } = useCopied();
  const [busy, setBusy] = useState(false);
  const [confirming, setConfirming] = useState(false);
  const hasPrevious = position > 1;
  const hasNext = position < count;
  const copied = copiedOf === screenshot.name;
  const file = screenshot.name;
  const picture = t`Screenshot from ${when}`;

  async function copy() {
    if (busy) return;
    const { name } = screenshot;
    setBusy(true);
    const done = await onCopy();
    setBusy(false);
    if (done) flash(name);
  }

  async function remove() {
    if (busy) return;
    setBusy(true);
    await onDelete();
    setBusy(false);
  }

  return (
    <ViewerShell
      label={picture}
      previous={hasPrevious ? () => onStep(position - 2) : null}
      next={hasNext ? () => onStep(position) : null}
      onClose={onClose}
      layered={confirming}
    >
      <div className="flex h-13 shrink-0 items-center gap-3 pr-3 pl-6">
        <div className="flex min-w-0 flex-1 flex-col">
          <span className="truncate text-sm font-semibold">{label}</span>
          <span className="text-muted-foreground truncate text-xs tabular-nums">
            {t({
              message: `${file} · ${position} of ${count}`,
              comment:
                "Under the screenshot's date: its file name, then where it is in the list",
            })}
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
          {copied ? t`Copied` : t`Copy`}
        </Button>
        <Button
          variant="outline"
          size="sm"
          aria-label={t`Show in folder`}
          onClick={onReveal}
        >
          <FolderOpen />
          {t({
            message: "Files",
            comment: "Button: shows the screenshot in its folder",
          })}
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
          {t`Delete`}
        </Button>
        <span className="bg-border mx-0.5 h-4 w-px" />
        <CloseButton label={t`Close`} className="mx-2" onClick={onClose} />
      </div>
      <div className="flex min-h-0 flex-1 items-stretch px-2 pb-4">
        <IconButton
          label={t`Previous screenshot`}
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
            alt={picture}
            draggable={false}
            className={cn(
              "ring-edge max-h-full max-w-full rounded-md ring-1",
              busy && "opacity-60",
            )}
          />
        </div>
        <IconButton
          label={t`Next screenshot`}
          className={STEP_BUTTON}
          disabled={!hasNext}
          onClick={() => onStep(position)}
        >
          <ChevronRight />
        </IconButton>
      </div>
      <ConfirmDialog
        open={confirming}
        title={t`Delete screenshot?`}
        description={t`${file} is moved to the recycle bin.`}
        confirmLabel={t`Delete`}
        tone="destructive"
        onClose={() => setConfirming(false)}
        onConfirm={() => void remove()}
      />
    </ViewerShell>
  );
}
