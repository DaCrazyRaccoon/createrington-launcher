import { useEffect, useRef, useState } from "react";
import { Button } from "@createrington/ui";
import { ChevronLeft, ChevronRight, FolderOpen, Trash2 } from "lucide-react";
import { sizeLine, type Schematic } from "@/lib/schematics";
import { CloseButton } from "@/components/ui/close-button";
import { MaterialsList } from "@/pages/modpack/schematics/components/MaterialsList";
import { SchematicCanvas } from "@/pages/modpack/schematics/components/SchematicCanvas";
import { useSchematicView } from "@/pages/modpack/schematics/hooks/use-schematic-view";

interface SchematicViewerProps {
  instance: string;
  schematic: Schematic;
  position: number;
  count: number;
  onStep: (to: number) => void;
  onClose: () => void;
  onDelete: () => Promise<boolean>;
  onReveal: () => void;
  onOpenScreenshots: () => void;
}

interface Highlight {
  file: string;
  name: string | null;
}

interface Keys {
  previous: (() => void) | null;
  next: (() => void) | null;
  close: () => void;
}

const FOCUSABLE = "button:not([disabled]), [role=slider]";
const STEP_BUTTON =
  "text-muted-foreground hover:text-foreground grid w-10 shrink-0 place-items-center rounded-md transition-colors hover:bg-white/8 disabled:pointer-events-none disabled:opacity-30 [&_svg]:size-7";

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

function onSlider(event: KeyboardEvent): boolean {
  return (
    event.target instanceof HTMLElement &&
    event.target.closest("[role=slider]") !== null
  );
}

export function SchematicViewer({
  instance,
  schematic,
  position,
  count,
  onStep,
  onClose,
  onDelete,
  onReveal,
  onOpenScreenshots,
}: SchematicViewerProps) {
  const dialog = useRef<HTMLDivElement>(null);
  const keys = useRef<Keys>({ previous: null, next: null, close: onClose });
  const [busy, setBusy] = useState(false);
  const [highlight, setHighlight] = useState<Highlight>({
    file: schematic.file,
    name: null,
  });
  const { view, atlas, failure } = useSchematicView(instance, schematic.file);
  const highlighted = highlight.file === schematic.file ? highlight.name : null;
  const setHighlighted = (name: string | null) =>
    setHighlight({ file: schematic.file, name });
  const hasPrevious = position > 1;
  const hasNext = position < count;
  const label = `Schematic ${schematic.name}`;
  const meta = sizeLine(schematic);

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
      if (document.pointerLockElement) {
        return;
      } else if (event.key === "Escape") {
        event.preventDefault();
        now.close();
      } else if (onSlider(event)) {
        return;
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
      aria-label={label}
      tabIndex={-1}
      className="bg-background fixed inset-x-0 top-9 bottom-0 z-50 flex flex-col text-sm outline-none"
    >
      <div className="flex h-13 shrink-0 items-center gap-3 pr-3 pl-6">
        <div className="flex min-w-0 flex-1 flex-col">
          <span className="truncate text-sm font-semibold">
            {schematic.name}
          </span>
          <span className="text-muted-foreground truncate text-xs tabular-nums">
            {meta ? `${meta} · ` : ""}
            {position} of {count}
          </span>
        </div>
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
      <div className="flex min-h-0 flex-1 items-stretch gap-2 pr-4 pb-4 pl-2">
        <button
          type="button"
          aria-label="Previous schematic"
          className={STEP_BUTTON}
          disabled={!hasPrevious}
          onClick={() => onStep(position - 2)}
        >
          <ChevronLeft />
        </button>
        <SchematicCanvas
          key={`${instance}/${schematic.file}`}
          instance={instance}
          name={schematic.name}
          view={view}
          failure={failure}
          label={label}
          highlighted={highlighted}
          onHighlight={setHighlighted}
          onOpenScreenshots={onOpenScreenshots}
        />
        <button
          type="button"
          aria-label="Next schematic"
          className={STEP_BUTTON}
          disabled={!hasNext}
          onClick={() => onStep(position)}
        >
          <ChevronRight />
        </button>
        <MaterialsList
          view={view}
          atlas={atlas}
          highlighted={highlighted}
          onHighlight={setHighlighted}
        />
      </div>
    </div>
  );
}
