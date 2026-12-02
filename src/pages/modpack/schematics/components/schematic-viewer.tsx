import { useMemo, useRef, useState } from "react";
import { t } from "@lingui/core/macro";
import { ChevronLeft, ChevronRight } from "lucide-react";
import {
  AIR,
  blockName,
  listNames,
  editedLabel,
  placedBlocksOf,
  saveSchematic,
  sizeLine,
  suggestedName,
  type Material,
  type Schematic,
  type Swaps,
} from "@/lib/schematics";
import { showFailure, showSaved } from "@/components/toasts/show";
import type { CanvasKeys } from "@/lib/viewer-keys";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { IconButton } from "@/components/ui/icon-button";
import { ViewerShell } from "@/components/viewer-shell/viewer-shell";
import { MaterialsList } from "@/pages/modpack/schematics/components/materials-list";
import { SaveSchematicDialog } from "@/pages/modpack/schematics/components/save-schematic-dialog";
import { SchematicCanvas } from "@/pages/modpack/schematics/components/schematic-canvas";
import { SwapPicker } from "@/pages/modpack/schematics/components/swap-picker";
import { ViewerHeader } from "@/pages/modpack/schematics/components/viewer-header";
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

interface Discarding {
  then: (() => void) | null;
}

const NO_SWAPS: Swaps = {};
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
  const canvasKeys = useRef<CanvasKeys | null>(null);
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
  const [discarding, setDiscarding] = useState<Discarding | null>(null);
  const [deleting, setDeleting] = useState(false);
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
  const airName =
    names.get(AIR) ?? t({ message: "Air", comment: "The Minecraft block" });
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
  const name = schematic.name;
  const label = t`Schematic ${name}`;
  const meta = sizeLine(schematic);
  const askDiscard = (then: (() => void) | null) => setDiscarding({ then });
  const guarded = (go: () => void) => (swapCount > 0 ? askDiscard(go) : go());
  const layered = picking !== null || saving || discarding !== null || deleting;
  const changes = listNames(
    Object.entries(swaps).map(([fromId, toId]) => {
      const from = nameOf(fromId);
      const to = nameOf(toId);
      return t`${from} to ${to}`;
    }),
  );
  const summary = t({
    message: `${changes}.`,
    comment: "The block swaps to save, as in: Oak Planks to Spruce Planks.",
  });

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
      showSaved(t`Schematic saved`, written);
      onSaved(written);
    } catch (error) {
      showFailure(error);
    } finally {
      setWriting(false);
    }
  }

  return (
    <ViewerShell
      label={label}
      previous={hasPrevious ? () => guarded(() => onStep(position - 2)) : null}
      next={hasNext ? () => guarded(() => onStep(position)) : null}
      onClose={() => guarded(onClose)}
      layered={layered}
      canvas={canvasKeys}
    >
      <ViewerHeader
        name={schematic.name}
        meta={meta}
        position={position}
        count={count}
        edited={swapCount > 0 ? editedLabel(swaps) : null}
        swapping={swapping}
        busy={busy}
        onDiscard={() => askDiscard(null)}
        onSave={() => setSaving(true)}
        onReveal={onReveal}
        onDelete={() => setDeleting(true)}
        onClose={() => guarded(onClose)}
      />
      <div className="flex min-h-0 flex-1 items-stretch gap-2 pr-4 pb-4 pl-2">
        <IconButton
          label={t`Previous schematic`}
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
          keys={canvasKeys}
          highlighted={highlighted}
          onHighlight={setHighlighted}
          onOpenScreenshots={onOpenScreenshots}
        />
        <IconButton
          label={t`Next schematic`}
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
        summary={summary}
        taken={taken}
        busy={writing}
        onClose={() => setSaving(false)}
        onSave={(name) => void save(name)}
      />
      <ConfirmDialog
        open={discarding !== null}
        title={t`Discard changes?`}
        description={t`Changes since the last save will be lost.`}
        confirmLabel={t`Discard`}
        tone="destructive"
        onClose={() => setDiscarding(null)}
        onConfirm={() => {
          setSwaps(NO_SWAPS);
          discarding?.then?.();
        }}
      />
      <ConfirmDialog
        open={deleting}
        title={t`Delete ${name}?`}
        description={t`The schematic is moved to the recycle bin.`}
        confirmLabel={t`Delete`}
        tone="destructive"
        onClose={() => setDeleting(false)}
        onConfirm={() => void remove()}
      />
    </ViewerShell>
  );
}
