import { t } from "@lingui/core/macro";
import type { CameraMode } from "@/pages/modpack/schematics/hooks/use-schematic-camera";

function hintOf(mode: CameraMode, locked: boolean, picking: boolean): string {
  if (locked) {
    if (mode === "flight") return t`W A S D to move, Esc to stop`;
    if (mode === "walk") return t`W A S D to walk, Esc to stop`;
    return "";
  }
  if (picking) {
    return t`Click a block to select its material, right-click to clear`;
  }
  if (mode === "orbit") return t`Drag to rotate, scroll to zoom`;
  return t`Click to start`;
}

interface ViewerHintProps {
  mode: CameraMode;
  locked: boolean;
  picking: boolean;
}

export function ViewerHint({ mode, locked, picking }: ViewerHintProps) {
  const hint = hintOf(mode, locked, picking);
  if (!hint) return null;
  return (
    <span className="bg-background/60 text-muted-foreground pointer-events-none absolute bottom-15.5 left-1/2 -translate-x-1/2 rounded-md px-2 py-0.5 text-xs whitespace-nowrap">
      {hint}
    </span>
  );
}
