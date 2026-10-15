import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { Button, cn } from "@createrington/ui";
import {
  Check,
  ChevronLeft,
  ChevronRight,
  Copy,
  FolderOpen,
  Trash2,
} from "lucide-react";
import type { Screenshot } from "../lib/screenshots";
import { CloseButton } from "./close-button";

interface ScreenshotViewerProps {
  screenshot: Screenshot;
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
const STEP_BUTTON =
  "text-muted-foreground hover:text-foreground grid w-12 shrink-0 place-items-center rounded-md transition-colors hover:bg-white/8 disabled:pointer-events-none disabled:opacity-30 [&_svg]:size-7";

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
  const dialog = useRef<HTMLDivElement>(null);
  const [copied, setCopied] = useState(false);
  const [busy, setBusy] = useState(false);
  const hasPrevious = position > 1;
  const hasNext = position < count;

  useEffect(() => {
    dialog.current?.focus();
  }, []);

  useEffect(() => {
    if (!copied) return;
    const timer = setTimeout(() => setCopied(false), COPIED_MS);
    return () => clearTimeout(timer);
  }, [copied, screenshot.name]);

  function onKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    if (event.key === "Escape") {
      event.preventDefault();
      onClose();
    } else if (event.key === "ArrowLeft" && hasPrevious) {
      event.preventDefault();
      onStep(position - 2);
    } else if (event.key === "ArrowRight" && hasNext) {
      event.preventDefault();
      onStep(position);
    }
  }

  async function copy() {
    if (busy) return;
    setBusy(true);
    const done = await onCopy();
    setBusy(false);
    if (done) setCopied(true);
  }

  async function remove() {
    if (busy) return;
    setBusy(true);
    await onDelete();
    setBusy(false);
  }

  return (
    <div
      ref={dialog}
      role="dialog"
      aria-modal="true"
      aria-label={`Screenshot from ${label}`}
      tabIndex={-1}
      className="bg-background fixed inset-x-0 top-9 bottom-0 z-50 flex flex-col text-sm outline-none"
      onKeyDown={onKeyDown}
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
          size="sm"
          className="text-destructive hover:text-destructive"
          aria-disabled={busy || undefined}
          onClick={remove}
        >
          <Trash2 />
          Delete
        </Button>
        <span className="bg-border mx-0.5 h-4 w-px" />
        <CloseButton label="Close" className="mx-2" onClick={onClose} />
      </div>
      <div className="flex min-h-0 flex-1 items-stretch px-2 pb-4">
        <button
          type="button"
          aria-label="Previous screenshot"
          className={STEP_BUTTON}
          disabled={!hasPrevious}
          onClick={() => onStep(position - 2)}
        >
          <ChevronLeft />
        </button>
        <div className="flex min-h-0 min-w-0 flex-1 items-center justify-center px-2">
          <img
            key={screenshot.name}
            src={screenshot.url}
            alt={`Screenshot from ${label}`}
            draggable={false}
            className={cn(
              "max-h-full max-w-full rounded-md ring-1 ring-white/8",
              busy && "opacity-60",
            )}
          />
        </div>
        <button
          type="button"
          aria-label="Next screenshot"
          className={STEP_BUTTON}
          disabled={!hasNext}
          onClick={() => onStep(position)}
        >
          <ChevronRight />
        </button>
      </div>
    </div>
  );
}
