import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type PointerEvent,
  type WheelEvent,
} from "react";
import { Button, Slider } from "@createrington/ui";
import { RotateCcw } from "lucide-react";
import type { Camera, Scene } from "@/lib/schematicScene";
import { layerLabel, type SchematicView } from "@/lib/schematics";

interface SchematicCanvasProps {
  view: SchematicView | null;
  failure: string | null;
  label: string;
}

const TURN_PER_PIXEL = 0.01;
const ZOOM_PER_WHEEL = 0.0015;
const MIN_DISTANCE = 2;
const MAX_ZOOM_OUT = 4;
const MAX_PITCH = 1.5;

export function SchematicCanvas({
  view,
  failure,
  label,
}: SchematicCanvasProps) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const scene = useRef<Scene | null>(null);
  const camera = useRef<Camera | null>(null);
  const start = useRef<Camera | null>(null);
  const frame = useRef(0);
  const drag = useRef<{ x: number; y: number } | null>(null);
  const [ready, setReady] = useState(false);
  const [layers, setLayers] = useState<number | null>(null);
  const height = view?.size[1] ?? 1;
  const shownLayers = layers ?? height;

  const redraw = useCallback(() => {
    cancelAnimationFrame(frame.current);
    frame.current = requestAnimationFrame(() => {
      const element = canvas.current;
      const now = camera.current;
      if (!element || !now || !scene.current) return;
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
      scene.current.draw(now, width, tall);
    });
  }, []);

  useEffect(() => {
    const element = canvas.current;
    if (!view || !element) return;
    const gl = element.getContext("webgl");
    if (!gl) return;
    let stopped = false;
    void import("@/lib/schematicScene").then(
      async ({ boundsOf, createScene, fitCamera }) => {
        const fitted = fitCamera(boundsOf(view));
        start.current = fitted;
        camera.current = { ...fitted };
        const made = await createScene(gl, view, () => {
          if (!stopped) redraw();
        });
        if (stopped) {
          made.dispose();
          return;
        }
        scene.current = made;
        setReady(true);
        redraw();
      },
    );
    const resized = new ResizeObserver(() => redraw());
    resized.observe(element);
    return () => {
      stopped = true;
      resized.disconnect();
      cancelAnimationFrame(frame.current);
      scene.current?.dispose();
      scene.current = null;
    };
  }, [view, redraw]);

  function turn(event: PointerEvent<HTMLCanvasElement>) {
    const from = drag.current;
    const now = camera.current;
    if (!from || !now) return;
    now.yaw += (event.clientX - from.x) * TURN_PER_PIXEL;
    now.pitch = Math.max(
      -MAX_PITCH,
      Math.min(
        MAX_PITCH,
        now.pitch + (event.clientY - from.y) * TURN_PER_PIXEL,
      ),
    );
    drag.current = { x: event.clientX, y: event.clientY };
    redraw();
  }

  function zoom(event: WheelEvent<HTMLCanvasElement>) {
    const now = camera.current;
    const fitted = start.current;
    if (!now || !fitted) return;
    now.distance = Math.max(
      MIN_DISTANCE,
      Math.min(
        fitted.distance * MAX_ZOOM_OUT,
        now.distance * Math.exp(event.deltaY * ZOOM_PER_WHEEL),
      ),
    );
    redraw();
  }

  function reset() {
    if (!start.current) return;
    camera.current = { ...start.current };
    redraw();
  }

  function showLayers(top: number) {
    setLayers(top);
    void scene.current?.showLayers(top).then(redraw);
  }

  return (
    <div className="bg-background relative flex min-h-0 min-w-0 flex-1 overflow-hidden rounded-md ring-1 ring-white/8">
      <canvas
        ref={canvas}
        aria-label={label}
        className="size-full cursor-grab touch-none active:cursor-grabbing"
        onPointerDown={(event) => {
          event.currentTarget.setPointerCapture(event.pointerId);
          drag.current = { x: event.clientX, y: event.clientY };
        }}
        onPointerMove={turn}
        onPointerUp={() => {
          drag.current = null;
        }}
        onWheel={zoom}
      />
      {failure !== null ? (
        <p className="text-muted-foreground absolute inset-0 grid place-items-center px-6 text-center">
          {failure}
        </p>
      ) : !ready ? (
        <p className="text-muted-foreground absolute inset-0 grid place-items-center">
          Loading the blocks
        </p>
      ) : null}
      <span className="text-muted-foreground pointer-events-none absolute top-3 left-3.5 text-xs">
        Drag to turn, scroll to zoom
      </span>
      <Button
        variant="ghost"
        size="icon-sm"
        aria-label="Reset the view"
        className="text-muted-foreground absolute top-2 right-2"
        disabled={!ready}
        onClick={reset}
      >
        <RotateCcw />
      </Button>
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
