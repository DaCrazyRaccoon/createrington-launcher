import { useEffect, useMemo, useRef, useState } from "react";
import { ChevronLeft, ChevronRight } from "lucide-react";
import {
  AIR,
  blockName,
  listNames,
  modifiedLabel,
  placedBlocksOf,
  saveSchematic,
  sizeLine,
  suggestedName,
  type Material,
  type Schematic,
  type Swaps,
} from "@/lib/schematics";
import { showFailure, showSaved } from "@/lib/toasts";
import { IconButton } from "@/components/ui/icon-button";
import { MaterialsList } from "@/pages/modpack/schematics/components/MaterialsList";
import { SaveSchematicDialog } from "@/pages/modpack/schematics/components/SaveSchematicDialog";
import { SchematicCanvas } from "@/pages/modpack/schematics/components/SchematicCanvas";
import { SwapPicker } from "@/pages/modpack/schematics/components/SwapPicker";
import {
  DeleteSchematicAlert,
  DiscardChangesAlert,
} from "@/pages/modpack/schematics/components/ViewerAlerts";
import { ViewerHeader } from "@/pages/modpack/schematics/components/ViewerHeader";
import { useBlockCatalog } from "@/pages/modpack/schematics/hooks/use-block-catalog";
import { useSchematicView } from "@/pages/modpack/schematics/hooks/use-schematic-view";
import { useViewerKeys } from "@/pages/modpack/schematics/hooks/use-viewer-keys";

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

interface Discarding {
  open: boolean;
  what: string;
  then: (() => void) | null;
}

const NO_SWAPS: Swaps = {};
const NOT_DISCARDING: Discarding = { open: false, what: "", then: null };
const STEP_BUTTON = "w-10 [&_svg]:size-7";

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
  const placed = useMemo(() => (view ? placedBlocksOf(view) : []), [view]);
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
      hasAir
        ? { id: AIR, name: airName, count: airCount, icon: null, blocks: [AIR] }
        : null,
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
  const layered =
    picking !== null || saving || discarding.open || deleting.open;

  useViewerKeys(dialog, {
    previous: hasPrevious ? () => guarded(() => onStep(position - 2)) : null,
    next: hasNext ? () => guarded(() => onStep(position)) : null,
    close: () => guarded(onClose),
    layered,
  });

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
      <ViewerHeader
        name={schematic.name}
        meta={meta}
        position={position}
        count={count}
        modified={swapCount > 0 ? modifiedLabel(swaps) : null}
        swapping={swapping}
        busy={busy}
        onDiscard={() => askDiscard(null)}
        onSave={() => setSaving(true)}
        onReveal={onReveal}
        onDelete={() => setDeleting({ open: true, name: schematic.name })}
        onClose={() => guarded(onClose)}
      />
      <div className="flex min-h-0 flex-1 items-stretch gap-2 pr-4 pb-4 pl-2">
        <IconButton
          label="Previous schematic"
          className={STEP_BUTTON}
          disabled={!hasPrevious}
          onClick={() => guarded(() => onStep(position - 2))}
        >
          <ChevronLeft />
        </IconButton>
        <SchematicCanvas
          key={`${instance}/${schematic.file}`}
          instance={instance}
          name={schematic.name}
          view={view}
          failure={failure}
          label={label}
          layered={layered}
          highlighted={highlighted}
          onHighlight={setHighlighted}
          onOpenScreenshots={onOpenScreenshots}
        />
        <IconButton
          label="Next schematic"
          className={STEP_BUTTON}
          disabled={!hasNext}
          onClick={() => guarded(() => onStep(position))}
        >
          <ChevronRight />
        </IconButton>
        <MaterialsList
          view={view}
          cleared={cleared}
          highlighted={highlighted}
          swappedFrom={swappedFrom}
          picking={picking}
          picker={(block) => (
            <SwapPicker
              from={block}
              materials={placed}
              swappedTo={Object.values(swaps)}
              catalog={catalog}
              onPick={(picked) => {
                const counts = { ...counted };
                for (const from of Object.keys(picked)) {
                  const found = placed.find((row) => row.id === from);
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
      <DiscardChangesAlert
        open={discarding.open}
        what={discarding.what}
        onCancel={() => setDiscarding({ ...discarding, open: false })}
        onDiscard={() => {
          setDiscarding({ ...discarding, open: false });
          setSwaps(NO_SWAPS);
          discarding.then?.();
        }}
      />
      <DeleteSchematicAlert
        open={deleting.open}
        name={deleting.name}
        onCancel={() => setDeleting({ ...deleting, open: false })}
        onDelete={() => {
          setDeleting({ ...deleting, open: false });
          void remove();
        }}
      />
    </div>
  );
}
