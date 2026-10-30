import { useCallback, useEffect, useRef, useState } from "react";
import { Button, Slider, Tabs, TabsList } from "@createrington/ui";
import { Footprints, Orbit, Plane, RotateCcw, Sun } from "lucide-react";
import type { Camera, Scene } from "@/lib/schematicScene";
import { layerLabel, type SchematicView } from "@/lib/schematics";
import type { Solids } from "@/lib/walking";
import { SegmentTab } from "@/components/ui/tabs";
import {
  useSchematicCamera,
  type CameraMode,
} from "@/pages/modpack/schematics/hooks/use-schematic-camera";

interface SchematicCanvasProps {
  view: SchematicView | null;
  failure: string | null;
  label: string;
}

const MODES: { id: CameraMode; label: string; icon: typeof Orbit }[] = [
  { id: "orbit", label: "Orbit", icon: Orbit },
  { id: "flight", label: "Fly", icon: Plane },
  { id: "walk", label: "Walk", icon: Footprints },
];

const CANNOT_DRAW = "This schematic could not be drawn.";

const HINTS: Record<CameraMode, string> = {
  orbit: "Drag to turn, scroll to zoom",
  flight: "Click to take the controls",
  walk: "Click to take the controls",
};
const HELD_HINTS: Record<CameraMode, string> = {
  orbit: "",
  flight:
    "W A S D to move, Space and Shift for up and down, Ctrl to sprint, scroll for speed, Esc to let go",
  walk: "W A S D to walk, Space to jump, Ctrl to sprint, Shift to sneak, Esc to let go",
};
export function SchematicCanvas({
  view,
  failure,
  label,
}: SchematicCanvasProps) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const scene = useRef<Scene | null>(null);
  const [ready, setReady] = useState(false);
  const [layers, setLayers] = useState<number | null>(null);
  const [lit, setLit] = useState(true);
  const [broken, setBroken] = useState(false);
  const litRef = useRef(lit);
  const height = view?.size[1] ?? 1;
  const shownLayers = layers ?? height;

  const draw = useCallback((camera: Camera, floor = false) => {
    const element = canvas.current;
    if (!element || !scene.current) return;
    const width = Math.max(
      1,
      Math.round(element.clientWidth * devicePixelRatio),
    );
    const tall = Math.max(
      1,
      Math.round(element.clientHeight * devicePixelRatio),
    );
    if (element.width !== width) element.width = width;
    if (element.height !== tall) element.height = tall;
    scene.current.draw(camera, width, tall, floor);
  }, []);

  const solids = useCallback<Solids>(
    (low, high) => scene.current?.solids(low, high) ?? [],
    [],
  );

  const rig = useSchematicCamera({ canvas, draw, solids });
  const { fit, redraw } = rig;

  useEffect(() => {
    const element = canvas.current;
    if (!view || !element) return;
    const gl = element.getContext("webgl");
    if (!gl) return;
    let stopped = false;
    setBroken(false);
    void import("@/lib/schematicScene")
      .then(async ({ boundsOf, centerOf, createScene, fitCamera }) => {
        const bounds = boundsOf(view);
        const made = await createScene(gl, view, () => {
          if (!stopped) redraw();
        });
        if (stopped) {
          made.dispose();
          return;
        }
        made.setLit(litRef.current);
        scene.current = made;
        setReady(true);
        fit(fitCamera(bounds), centerOf(bounds), view.size);
      })
      .catch(() => {
        if (!stopped) setBroken(true);
      });
    const resized = new ResizeObserver(() => redraw());
    resized.observe(element);
    return () => {
      stopped = true;
      resized.disconnect();
      scene.current?.dispose();
      scene.current = null;
    };
  }, [view, fit, redraw]);

  function showLayers(top: number) {
    setLayers(top);
    void scene.current?.showLayers(top).then(redraw);
  }

  function toggleSun() {
    const next = !lit;
    litRef.current = next;
    setLit(next);
    scene.current?.setLit(next);
    redraw();
  }

  const hint = rig.locked ? HELD_HINTS[rig.mode] : HINTS[rig.mode];

  return (
    <div className="bg-background relative flex min-h-0 min-w-0 flex-1 overflow-hidden rounded-md ring-1 ring-white/8">
      <canvas
        ref={canvas}
        aria-label={label}
        className={
          rig.mode === "orbit"
            ? "size-full cursor-grab touch-none active:cursor-grabbing"
            : "size-full cursor-crosshair touch-none"
        }
        onPointerDown={rig.onPointerDown}
        onPointerMove={rig.onPointerMove}
        onPointerUp={rig.onPointerUp}
        onPointerCancel={rig.onPointerUp}
        onWheel={rig.onWheel}
      />
      {failure !== null || broken ? (
        <p className="text-muted-foreground absolute inset-0 grid place-items-center px-6 text-center">
          {failure ?? CANNOT_DRAW}
        </p>
      ) : !ready ? (
        <p className="text-muted-foreground absolute inset-0 grid place-items-center">
          Loading the blocks
        </p>
      ) : null}
      <div className="absolute top-2 left-2 flex items-center gap-3">
        <Tabs
          value={rig.mode}
          className="contents"
          onValueChange={(next) => rig.setMode(next as CameraMode)}
        >
          <TabsList
            aria-label="How to move"
            className="bg-background/85 h-8 p-0.5 ring-1 ring-white/8"
          >
            {MODES.map(({ id, label: name, icon: Icon }) => (
              <SegmentTab key={id} value={id} disabled={!ready}>
                <Icon />
                {name}
              </SegmentTab>
            ))}
          </TabsList>
        </Tabs>
        <span className="text-muted-foreground pointer-events-none text-xs">
          {hint}
        </span>
      </div>
      <div className="absolute top-2 right-2 flex items-center gap-1">
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label="Sun"
          aria-pressed={lit}
          className={lit ? "text-foreground" : "text-muted-foreground"}
          disabled={!ready}
          onClick={toggleSun}
        >
          <Sun />
        </Button>
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label="Reset the view"
          className="text-muted-foreground"
          disabled={!ready}
          onClick={rig.reset}
        >
          <RotateCcw />
        </Button>
      </div>
      <div className="bg-background/85 absolute inset-x-3 bottom-3 flex h-10 items-center gap-3 rounded-lg px-3.5 ring-1 ring-white/8">
        <span className="text-muted-foreground text-xs">Layers</span>
        <Slider
          aria-label="Show the layers up to"
          className="min-w-0 flex-1"
          min={1}
          max={height}
          step={1}
          value={[shownLayers]}
          disabled={!ready || height <= 1}
          onValueChange={([top]) => {
            if (top !== undefined) setLayers(top);
          }}
          onValueCommit={([top]) => {
            if (top !== undefined) showLayers(top);
          }}
        />
        <span className="w-18 text-right text-xs tabular-nums">
          {layerLabel(shownLayers, height)}
        </span>
      </div>
    </div>
  );
}
