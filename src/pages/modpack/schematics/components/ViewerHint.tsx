import type { CameraMode } from "@/pages/modpack/schematics/hooks/use-schematic-camera";

const PICK_HINT = "Click a block to pick its material, right click to clear";

const HINTS: Record<CameraMode, string> = {
  orbit: "Drag to turn, scroll to zoom",
  flight: "Click to take the controls",
  walk: "Click to take the controls",
};
const HELD_HINTS: Record<CameraMode, string> = {
  orbit: "",
  flight: "W A S D to move, Esc to let go",
  walk: "W A S D to walk, Esc to let go",
};

interface ViewerHintProps {
  mode: CameraMode;
  locked: boolean;
  picking: boolean;
}

export function ViewerHint({ mode, locked, picking }: ViewerHintProps) {
  const hint = locked ? HELD_HINTS[mode] : picking ? PICK_HINT : HINTS[mode];
  if (!hint) return null;
  return (
    <span className="bg-background/60 text-muted-foreground pointer-events-none absolute bottom-15.5 left-1/2 -translate-x-1/2 rounded-md px-2 py-0.5 text-xs whitespace-nowrap">
      {hint}
    </span>
  );
}
