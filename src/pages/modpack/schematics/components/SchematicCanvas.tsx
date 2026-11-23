import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type PointerEvent,
} from "react";
import {
  boundsOf,
  centerOf,
  fitCamera,
  rayOf,
  type Camera,
  type Pick,
} from "@/lib/schematic/camera";
import type { Scene } from "@/lib/schematic/scene";
import type { Vec3 } from "@/lib/schematic/vectors";
import type { Solids } from "@/lib/schematic/walking";
import { blockName, type SchematicView } from "@/lib/schematics";
import { loadChunk, logError } from "@/lib/uiLog";
import {
  pressesControl,
  isTypingIn,
  viewerAction,
  type ViewerAction,
} from "@/lib/viewerKeys";
import { useThemeLook } from "@/hooks/use-theme-look";
import { PlaybackBar } from "@/pages/modpack/schematics/components/PlaybackBar";
import { ViewerActions } from "@/pages/modpack/schematics/components/ViewerActions";
import {
  ViewerToolbar,
  type Tool,
} from "@/pages/modpack/schematics/components/ViewerToolbar";
import { useCanvasRecording } from "@/pages/modpack/schematics/hooks/use-canvas-recording";
import { ViewerHint } from "@/pages/modpack/schematics/components/ViewerHint";
import { useSchematicCamera } from "@/pages/modpack/schematics/hooks/use-schematic-camera";
import {
  useSchematicCapture,
  type LastDraw,
} from "@/pages/modpack/schematics/hooks/use-schematic-capture";
import { useSchematicPlayback } from "@/pages/modpack/schematics/hooks/use-schematic-playback";

interface SchematicCanvasProps {
  instance: string;
  name: string;
  view: SchematicView | null;
  failure: string | null;
  label: string;
  layered: boolean;
  highlighted: string | null;
  onHighlight: (name: string | null) => void;
  onOpenScreenshots?: () => void;
}

const CLICK_SLACK_PX = 4;

function isSamePick(a: Pick | null, b: Pick | null): boolean {
  if (a === null || b === null) return a === b;
  return (
    a.name === b.name &&
    a.pos[0] === b.pos[0] &&
    a.pos[1] === b.pos[1] &&
    a.pos[2] === b.pos[2]
  );
}

const MIDDLE_BUTTON = 1;
const RIGHT_BUTTON = 2;

const CANNOT_DRAW = "This schematic could not be drawn.";

export function SchematicCanvas({
  instance,
  name,
  view,
  failure,
  label,
  layered,
  highlighted,
  onHighlight,
  onOpenScreenshots,
}: SchematicCanvasProps) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const scene = useRef<Scene | null>(null);
  const lastDraw = useRef<LastDraw | null>(null);
  const center = useRef<Vec3>([0, 0, 0]);
  const pressedAt = useRef<[number, number] | null>(null);
  const dragging = useRef(false);
  const [looked, setLooked] = useState<Pick | null>(null);
  const lookedRef = useRef<Pick | null>(null);
  const [ready, setReady] = useState(false);
  const [lit, setLit] = useState(true);
  const [tool, setTool] = useState<Tool>("drag");
  const [heldDrag, setHeldDrag] = useState(false);
  const [broken, setBroken] = useState(false);
  const litRef = useRef(lit);
  const theme = useThemeLook();
  const themeRef = useRef(theme);
  const fitted = useRef(false);
  const highlightRef = useRef(highlighted);
  const recordingRef = useRef(false);
  const actions = useRef<(action: ViewerAction) => void>(() => undefined);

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
    lastDraw.current = { camera, floor };
    scene.current.draw(camera, width, tall, floor, recordingRef.current);
    if (document.pointerLockElement === element) {
      look(camera, element.clientWidth / 2, element.clientHeight / 2);
    }
  }, []);

  function look(camera: Camera, px: number, py: number) {
    const element = canvas.current;
    const made = scene.current;
    if (!element || !made) return;
    const ray = rayOf(
      camera,
      center.current,
      element.clientWidth,
      element.clientHeight,
      px,
      py,
    );
    const found = made.pick(ray);
    if (isSamePick(found, lookedRef.current)) return;
    lookedRef.current = found;
    setLooked(found);
  }

  function lookAway() {
    if (lookedRef.current === null) return;
    lookedRef.current = null;
    setLooked(null);
  }

  const solids = useCallback<Solids>(
    (low, high) => scene.current?.solids(low, high) ?? [],
    [],
  );

  const rig = useSchematicCamera({ canvas, draw, solids });
  const { fit, redraw } = rig;
  const playback = useSchematicPlayback({
    scene,
    ready,
    orbiting: rig.mode === "orbit",
    redraw,
    setDrift: rig.setDrift,
  });
  const { resume } = playback;
  const recorder = useCanvasRecording(canvas, name, redraw, recordingRef);
  const { shot, capture } = useSchematicCapture({
    canvas,
    scene,
    lastDraw,
    redraw,
    instance,
    name,
    onOpenScreenshots,
  });

  useEffect(() => {
    const element = canvas.current;
    if (!view || !element) return;
    const gl = element.getContext("webgl");
    if (!gl) return;
    let stopped = false;
    setBroken(false);
    void loadChunk(() => import("@/lib/schematic/scene"))
      .then(async ({ createScene }) => {
        const bounds = boundsOf(view);
        const made = await createScene(gl, view, () => {
          if (!stopped) redraw();
        });
        if (stopped) {
          made.dispose();
          return;
        }
        made.setLit(litRef.current);
        made.setLook(themeRef.current);
        made.setHighlight(highlightRef.current);
        scene.current = made;
        center.current = centerOf(bounds);
        setReady(true);
        resume();
        if (fitted.current) {
          redraw();
        } else {
          fitted.current = true;
          fit(fitCamera(bounds), centerOf(bounds), view.size);
        }
      })
      .catch((error: unknown) => {
        if (stopped) return;
        logError("error", "schematic", error, `\nSchematic: ${name}`);
        setBroken(true);
      });
    const resized = new ResizeObserver(() => redraw());
    resized.observe(element);
    return () => {
      stopped = true;
      resized.disconnect();
      scene.current?.dispose();
      scene.current = null;
    };
  }, [view, name, fit, redraw, resume]);

  useEffect(() => {
    themeRef.current = theme;
    scene.current?.setLook(theme);
    redraw();
  }, [theme, redraw]);

  function toggleSun() {
    const next = !lit;
    litRef.current = next;
    setLit(next);
    scene.current?.setLit(next);
    redraw();
  }

  actions.current = (action) => {
    if (!ready) return;
    if (action === "orbit" || action === "flight" || action === "walk") {
      rig.setMode(action);
    } else if (action === "pick" || action === "drag") {
      setTool(action);
    } else if (action === "capture") {
      capture();
    } else if (action === "lighting") {
      toggleSun();
    } else if (action === "reset") {
      rig.reset();
    } else if (action === "play") {
      playback.toggle();
    } else if (action === "layer-down") {
      playback.stepLayer(-1);
    } else {
      playback.stepLayer(1);
    }
  };

  useEffect(() => {
    if (layered) return;
    function onKeyDown(event: KeyboardEvent) {
      if (document.pointerLockElement || isTypingIn(event.target)) return;
      const action = viewerAction(event);
      if (!action || pressesControl(action, event.target)) return;
      event.preventDefault();
      actions.current(action);
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [layered]);

  useEffect(() => {
    highlightRef.current = highlighted;
    scene.current?.setHighlight(highlighted);
    redraw();
  }, [highlighted, redraw]);

  const picking = rig.mode === "orbit" && tool === "pick";

  function onPointerDown(event: PointerEvent<HTMLCanvasElement>) {
    pressedAt.current = [event.clientX, event.clientY];
    const drags = !picking || event.button === MIDDLE_BUTTON;
    dragging.current = drags;
    if (event.button === MIDDLE_BUTTON) event.preventDefault();
    if (picking && drags) setHeldDrag(true);
    if (drags) rig.onPointerDown(event);
  }

  function onPointerCancel() {
    dragging.current = false;
    setHeldDrag(false);
    rig.onPointerUp();
  }

  function onPointerMove(event: PointerEvent<HTMLCanvasElement>) {
    if (dragging.current) rig.onPointerMove(event);
    if (rig.mode !== "orbit" || !lastDraw.current) return;
    if (event.buttons !== 0 && dragging.current) {
      lookAway();
      return;
    }
    const box = event.currentTarget.getBoundingClientRect();
    look(
      lastDraw.current.camera,
      event.clientX - box.left,
      event.clientY - box.top,
    );
  }

  function onPointerUp(event: PointerEvent<HTMLCanvasElement>) {
    const dragged = dragging.current;
    dragging.current = false;
    setHeldDrag(false);
    if (dragged) rig.onPointerUp();
    const pressed = pressedAt.current;
    pressedAt.current = null;
    if (!pressed || dragged || !picking || !lastDraw.current) return;
    const moved = Math.hypot(
      event.clientX - pressed[0],
      event.clientY - pressed[1],
    );
    if (moved > CLICK_SLACK_PX) return;
    if (event.button === RIGHT_BUTTON) {
      onHighlight(null);
      return;
    }
    const box = event.currentTarget.getBoundingClientRect();
    look(
      lastDraw.current.camera,
      event.clientX - box.left,
      event.clientY - box.top,
    );
    onHighlight(lookedRef.current?.listedAs ?? null);
  }

  return (
    <div className="bg-background relative flex min-h-0 min-w-0 flex-1 overflow-hidden rounded-md ring-1 ring-edge">
      <canvas
        ref={canvas}
        aria-label={label}
        className={
          picking
            ? heldDrag
              ? "size-full cursor-grabbing touch-none"
              : "size-full cursor-default touch-none"
            : rig.mode === "orbit"
              ? "size-full cursor-grab touch-none active:cursor-grabbing"
              : "size-full cursor-crosshair touch-none"
        }
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onPointerCancel={onPointerCancel}
        onPointerLeave={lookAway}
        onWheel={rig.onWheel}
        onContextMenu={(event) => event.preventDefault()}
      />
      {looked && view && (
        <div className="bg-background/85 pointer-events-none absolute top-2 left-1/2 flex h-8 max-w-[calc(100%-26rem)] -translate-x-1/2 items-center gap-2 rounded-lg px-3 text-xs ring-1 ring-edge">
          <span className="min-w-0 truncate font-medium">
            {blockName(looked.name, view.names)}
          </span>
          <span className="text-muted-foreground shrink-0 tabular-nums">
            {looked.pos.join(", ")}
          </span>
        </div>
      )}
      {failure !== null || broken ? (
        <p className="text-muted-foreground absolute inset-0 grid place-items-center px-6 text-center">
          {failure ?? CANNOT_DRAW}
        </p>
      ) : !ready ? (
        <p className="text-muted-foreground absolute inset-0 grid place-items-center">
          Loading the blocks
        </p>
      ) : null}
      <ViewerToolbar
        mode={rig.mode}
        tool={tool}
        ready={ready}
        onMode={rig.setMode}
        onTool={setTool}
      />
      <ViewerActions
        ready={ready}
        lit={lit}
        shot={shot}
        recording={recorder.recording}
        onLighting={toggleSun}
        onCapture={capture}
        onRecord={recorder.toggle}
        onReset={rig.reset}
      />
      {recorder.recording && (
        <div className="bg-background/85 text-destructive pointer-events-none absolute top-12 right-2 flex h-6 items-center gap-1.5 rounded-md px-2 text-[11px] ring-1 ring-current/40">
          <span className="size-1.5 rounded-full bg-current" />
          Recording
        </div>
      )}
      <ViewerHint mode={rig.mode} locked={rig.locked} picking={picking} />
      <PlaybackBar playback={playback} disabled={!ready} />
    </div>
  );
}
