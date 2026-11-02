import { useEffect, useRef, useState } from "react";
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
import { DestructiveButton } from "@/components/ui/destructive-button";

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

interface Keys {
  previous: (() => void) | null;
  next: (() => void) | null;
  close: () => void;
}

const COPIED_MS = 1500;
const FOCUSABLE = "button:not([disabled])";
const STEP_BUTTON =
  "text-muted-foreground hover:text-foreground grid w-12 shrink-0 place-items-center rounded-md transition-colors hover:bg-white/8 disabled:pointer-events-none disabled:opacity-30 [&_svg]:size-7";

function keepTabInside(dialog: HTMLElement, event: KeyboardEvent) {
  const focusable = Array.from(dialog.querySelectorAll<HTMLElement>(FOCUSABLE));
  const first = focusable[0];
  const last = focusable[focusable.length - 1];
  const active = document.activeElement;
  const inside = active instanceof Node && dialog.contains(active);
  if (!first || !last) {
    event.preventDefault();
    dialog.focus();
  } else if (event.shiftKey && (!inside || active === first)) {
    event.preventDefault();
    last.focus();
  } else if (!event.shiftKey && (!inside || active === last)) {
    event.preventDefault();
    first.focus();
  }
}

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
  const keys = useRef<Keys>({ previous: null, next: null, close: onClose });
  const [copiedOf, setCopiedOf] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const hasPrevious = position > 1;
  const hasNext = position < count;
  const copied = copiedOf === screenshot.name;

  useEffect(() => {
    keys.current = {
      previous: hasPrevious ? () => onStep(position - 2) : null,
      next: hasNext ? () => onStep(position) : null,
      close: onClose,
    };
  });

  useEffect(() => {
    dialog.current?.focus();
    function onKeyDown(event: KeyboardEvent) {
      const now = keys.current;
      if (event.key === "Escape") {
        event.preventDefault();
        now.close();
      } else if (event.key === "ArrowLeft" && now.previous) {
        event.preventDefault();
        now.previous();
      } else if (event.key === "ArrowRight" && now.next) {
        event.preventDefault();
        now.next();
      } else if (event.key === "Tab" && dialog.current) {
        keepTabInside(dialog.current, event);
      }
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  useEffect(() => {
    const active = document.activeElement;
    const inside = active instanceof Node && dialog.current?.contains(active);
    if (!inside) dialog.current?.focus();
  }, [hasPrevious, hasNext]);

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
    <div
      ref={dialog}
      role="dialog"
      aria-modal="true"
      aria-label={`Screenshot from ${label}`}
      tabIndex={-1}
      className="bg-background fixed inset-x-0 top-9 bottom-0 z-50 flex flex-col text-sm outline-none"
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
        <DestructiveButton
          size="sm"
          aria-disabled={busy || undefined}
          onClick={remove}
        >
          <Trash2 />
          Delete
        </DestructiveButton>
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
