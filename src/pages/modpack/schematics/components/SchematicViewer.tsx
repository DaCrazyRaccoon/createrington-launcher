import { useEffect, useMemo, useRef, useState } from "react";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  Button,
} from "@createrington/ui";
import {
  ChevronLeft,
  ChevronRight,
  FolderOpen,
  LoaderCircle,
  Save,
  Trash2,
} from "lucide-react";
import {
  AIR,
  blockName,
  listNames,
  materialsOf,
  modifiedLabel,
  saveSchematic,
  sizeLine,
  suggestedName,
  type Material,
  type Schematic,
  type Swaps,
} from "@/lib/schematics";
import { showFailure, showSaved } from "@/lib/toasts";
import { CloseButton } from "@/components/ui/close-button";
import { AlertDialogContent } from "@/components/ui/dialog";
import { MaterialsList } from "@/pages/modpack/schematics/components/MaterialsList";
import { SaveSchematicDialog } from "@/pages/modpack/schematics/components/SaveSchematicDialog";
import { SchematicCanvas } from "@/pages/modpack/schematics/components/SchematicCanvas";
import { SwapPicker } from "@/pages/modpack/schematics/components/SwapPicker";
import { useBlockCatalog } from "@/pages/modpack/schematics/hooks/use-block-catalog";
import { useSchematicView } from "@/pages/modpack/schematics/hooks/use-schematic-view";

interface SchematicViewerProps {
  instance: string;
  schematic: Schematic;
  position: number;
  count: number;
  taken: Set<string>;
  onStep: (to: number) => void;
  onClose: () => void;
  onDelete: () => Promise<boolean>;
  onReveal: () => void;
  onSaved: (file: string) => void;
  onOpenScreenshots?: () => void;
}

interface OfFile<T> {
  file: string;
  value: T;
}

interface Keys {
  previous: (() => void) | null;
  next: (() => void) | null;
  close: () => void;
  layered: boolean;
}

interface Discarding {
  open: boolean;
  what: string;
  then: (() => void) | null;
}

const NO_SWAPS: Swaps = {};
const NOT_DISCARDING: Discarding = { open: false, what: "", then: null };
const FOCUSABLE = "button:not([disabled]), [role=slider]";
const STEP_BUTTON =
  "text-muted-foreground hover:text-foreground grid w-10 shrink-0 place-items-center rounded-md transition-colors hover:bg-hover focus-ring-inset disabled:pointer-events-none disabled:opacity-30 [&_svg]:size-7";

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
  taken,
  onStep,
  onClose,
  onDelete,
  onReveal,
  onSaved,
  onOpenScreenshots,
}: SchematicViewerProps) {
  const dialog = useRef<HTMLDivElement>(null);
  const keys = useRef<Keys>({
    previous: null,
    next: null,
    close: onClose,
    layered: false,
  });
  const [busy, setBusy] = useState(false);
  const [highlight, setHighlight] = useState<OfFile<string | null>>({
    file: schematic.file,
    value: null,
  });
  const [edits, setEdits] = useState<OfFile<Swaps>>({
    file: schematic.file,
    value: NO_SWAPS,
  });
  const [pick, setPick] = useState<OfFile<string> | null>(null);
  const [counted, setCounted] = useState<Record<string, number>>({});
  const [saving, setSaving] = useState(false);
  const [writing, setWriting] = useState(false);
  const [discarding, setDiscarding] = useState(NOT_DISCARDING);
  const [deleting, setDeleting] = useState({ open: false, name: "" });
  const swaps = edits.file === schematic.file ? edits.value : NO_SWAPS;
  const picking = pick?.file === schematic.file ? pick.value : null;
  const swapCount = Object.keys(swaps).length;
  const catalog = useBlockCatalog(instance, picking !== null || swapCount > 0);
  const { view, failure, swapping } = useSchematicView(
    instance,
    schematic.file,
    swaps,
  );
  const materials = useMemo(() => (view ? materialsOf(view) : []), [view]);
  const names = useMemo(
    () =>
      new Map(
        (catalog.blocks ?? []).map((block) => [
          block.id,
          block.name ?? blockName(block.id, {}),
        ]),
      ),
    [catalog.blocks],
  );
  const nameOf = (id: string) =>
    names.get(id) ?? blockName(id, view?.names ?? {});
  const swappedFrom: Record<string, string[]> = {};
  for (const [from, to] of Object.entries(swaps)) {
    (swappedFrom[to] ??= []).push(nameOf(from));
  }
  const toAir = Object.entries(swaps).filter(([, to]) => to === AIR);
  const hasAir = toAir.length > 0;
  const airCount = toAir.reduce(
    (sum, [from]) => sum + (counted[`${schematic.file}/${from}`] ?? 0),
    0,
  );
  const airName = names.get(AIR) ?? "Air";
  const cleared = useMemo<Material | null>(
    () =>
      hasAir ? { id: AIR, name: airName, count: airCount, icon: null } : null,
    [hasAir, airName, airCount],
  );
  const highlighted =
    highlight.file === schematic.file ? highlight.value : null;
  const setHighlighted = (value: string | null) =>
    setHighlight({ file: schematic.file, value });
  const setSwaps = (value: Swaps) => setEdits({ file: schematic.file, value });
  const hasPrevious = position > 1;
  const hasNext = position < count;
  const label = `Schematic ${schematic.name}`;
  const meta = sizeLine(schematic);
  const askDiscard = (then: (() => void) | null) =>
    setDiscarding({
      open: true,
      what: `${modifiedLabel(swaps)} in ${schematic.name}`,
      then,
    });
  const guarded = (go: () => void) => (swapCount > 0 ? askDiscard(go) : go());

  useEffect(() => {
    keys.current = {
      previous: hasPrevious ? () => guarded(() => onStep(position - 2)) : null,
      next: hasNext ? () => guarded(() => onStep(position)) : null,
      close: () => guarded(onClose),
      layered: picking !== null || saving || discarding.open || deleting.open,
    };
  });

  useEffect(() => {
    dialog.current?.focus();
    function onKeyDown(event: KeyboardEvent) {
      const now = keys.current;
      if (
        document.pointerLockElement ||
        now.layered ||
        event.defaultPrevented
      ) {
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

  function undo(to: string) {
    setSwaps(
      Object.fromEntries(
        Object.entries(swaps).filter(([, target]) => target !== to),
      ),
    );
  }

  async function save(name: string | null) {
    if (writing) return;
    setWriting(true);
    try {
      const written = await saveSchematic(
        instance,
        schematic.file,
        swaps,
        name,
      );
      setSaving(false);
      setSwaps(NO_SWAPS);
      showSaved("Schematic saved", written);
      onSaved(written);
    } catch (error) {
      showFailure(error);
    } finally {
      setWriting(false);
    }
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
        {swapCount > 0 && (
          <>
            <span className="text-muted-foreground flex items-center gap-1.5 text-xs tabular-nums">
              {swapping && <LoaderCircle className="size-3.5 animate-spin" />}
              {modifiedLabel(swaps)}
            </span>
            <Button
              variant="outline"
              tone="destructive"
              size="sm"
              onClick={() => askDiscard(null)}
            >
              Discard
            </Button>
            <Button size="sm" onClick={() => setSaving(true)}>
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
            if (!busy) setDeleting({ open: true, name: schematic.name });
          }}
        >
          <Trash2 />
          Delete
        </Button>
        <span className="bg-border mx-0.5 h-4 w-px" />
        <CloseButton
          label="Close"
          className="mx-2"
          onClick={() => guarded(onClose)}
        />
      </div>
      <div className="flex min-h-0 flex-1 items-stretch gap-2 pr-4 pb-4 pl-2">
        <button
          type="button"
          aria-label="Previous schematic"
          className={STEP_BUTTON}
          disabled={!hasPrevious}
          onClick={() => guarded(() => onStep(position - 2))}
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
          onClick={() => guarded(() => onStep(position))}
        >
          <ChevronRight />
        </button>
        <MaterialsList
          view={view}
          cleared={cleared}
          highlighted={highlighted}
          swappedFrom={swappedFrom}
          picking={picking}
          picker={(material) => (
            <SwapPicker
              from={material}
              materials={materials}
              swappedTo={Object.values(swaps)}
              catalog={catalog}
              onPick={(picked) => {
                const counts = { ...counted };
                for (const from of Object.keys(picked)) {
                  const found = materials.find((row) => row.id === from);
                  if (found) counts[`${schematic.file}/${from}`] = found.count;
                }
                setCounted(counts);
                setSwaps({ ...swaps, ...picked });
                setPick(null);
              }}
              onClose={() => setPick(null)}
            />
          )}
          onHighlight={setHighlighted}
          onSwap={(id) => setPick({ file: schematic.file, value: id })}
          onUndo={undo}
          onClosePicker={() => setPick(null)}
        />
      </div>
      <SaveSchematicDialog
        open={saving}
        file={schematic.file}
        suggestion={suggestedName(schematic.name, swaps)}
        summary={`${listNames(
          Object.entries(swaps).map(
            ([from, to]) => `${nameOf(from)} to ${nameOf(to)}`,
          ),
        )}.`}
        taken={taken}
        busy={writing}
        onClose={() => setSaving(false)}
        onSave={(name) => void save(name)}
      />
      <AlertDialog
        open={discarding.open}
        onOpenChange={(open) => {
          if (!open) setDiscarding({ ...discarding, open: false });
        }}
      >
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>Discard the changes?</AlertDialogTitle>
            <AlertDialogDescription>
              {discarding.what}, not saved yet.
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>Keep editing</AlertDialogCancel>
            <AlertDialogAction
              tone="destructive"
              onClick={() => {
                setDiscarding({ ...discarding, open: false });
                setSwaps(NO_SWAPS);
                discarding.then?.();
              }}
            >
              Discard
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
      <AlertDialog
        open={deleting.open}
        onOpenChange={(open) => {
          if (!open) setDeleting({ ...deleting, open: false });
        }}
      >
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>Delete {deleting.name}?</AlertDialogTitle>
            <AlertDialogDescription>
              The schematic goes to the recycle bin.
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>Cancel</AlertDialogCancel>
            <AlertDialogAction
              tone="destructive"
              onClick={() => {
                setDeleting({ ...deleting, open: false });
                void remove();
              }}
            >
              Delete
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  );
}
