import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type PointerEvent,
} from "react";
import { Button, Slider, Tabs, TabsList } from "@createrington/ui";
import {
  Camera as CameraIcon,
  Check,
  Eye,
  Footprints,
  Hand,
  MousePointer2,
  Orbit,
  Plane,
  RotateCcw,
  Sun,
} from "lucide-react";
import {
  boundsOf,
  centerOf,
  fitCamera,
  rayOf,
  type Camera,
  type Pick,
} from "@/lib/schematicCamera";
import type { Scene } from "@/lib/schematicScene";
import { blockName, layerLabel, type SchematicView } from "@/lib/schematics";
import { captureName, saveScreenshot } from "@/lib/screenshots";
import { showFailure, showSaved } from "@/lib/toasts";
import { typingIn, viewerAction, type ViewerAction } from "@/lib/viewerKeys";
import type { Solids } from "@/lib/walking";
import { Hint } from "@/components/ui/hint";
import { SegmentTab } from "@/components/ui/tabs";
import {
  useSchematicCamera,
  type CameraMode,
} from "@/pages/modpack/schematics/hooks/use-schematic-camera";

interface SchematicCanvasProps {
  instance: string;
  name: string;
  view: SchematicView | null;
  failure: string | null;
  label: string;
  highlighted: string | null;
  onHighlight: (name: string | null) => void;
  onOpenScreenshots: () => void;
}

interface LastDraw {
  camera: Camera;
  floor: boolean;
}

const SAVED_TITLE = "Saved to Screenshots";
const SHOW_LABEL = "Show";
const PRESSED_BUTTON = "bg-white/10 text-primary hover:text-primary";
const SHOT_MS = 1500;
const CLICK_SLACK_PX = 4;
const ICON_BUTTON = "text-muted-foreground";

function samePick(a: Pick | null, b: Pick | null): boolean {
  if (a === null || b === null) return a === b;
  return (
    a.name === b.name &&
    a.pos[0] === b.pos[0] &&
    a.pos[1] === b.pos[1] &&
    a.pos[2] === b.pos[2]
  );
}

type Tool = "drag" | "pick";

interface IconTab<Id> {
  id: Id;
  label: string;
  key: string;
  icon: typeof Orbit;
}

const MODES: IconTab<CameraMode>[] = [
  { id: "orbit", label: "Orbit", key: "1", icon: Orbit },
  { id: "flight", label: "Fly", key: "2", icon: Plane },
  { id: "walk", label: "Walk", key: "3", icon: Footprints },
];

const TOOLS: IconTab<Tool>[] = [
  { id: "drag", label: "Drag", key: "H", icon: Hand },
  { id: "pick", label: "Pick", key: "V", icon: MousePointer2 },
];

const ICON_TAB =
  "w-7 px-0 aria-selected:bg-white/10 aria-selected:text-primary aria-selected:shadow-sm";
const MIDDLE_BUTTON = 1;

const CANNOT_DRAW = "This schematic could not be drawn.";
const PICK_HINT = "Click a block to pick its material";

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
  instance,
  name,
  view,
  failure,
  label,
  highlighted,
  onHighlight,
  onOpenScreenshots,
}: SchematicCanvasProps) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const scene = useRef<Scene | null>(null);
  const lastDraw = useRef<LastDraw | null>(null);
  const center = useRef<[number, number, number]>([0, 0, 0]);
  const pressedAt = useRef<[number, number] | null>(null);
  const dragging = useRef(false);
  const shotTimer = useRef(0);
  const [shot, setShot] = useState(false);
  const [looked, setLooked] = useState<Pick | null>(null);
  const lookedRef = useRef<Pick | null>(null);
  const [ready, setReady] = useState(false);
  const [layers, setLayers] = useState<number | null>(null);
  const [lit, setLit] = useState(true);
  const [xray, setXray] = useState(true);
  const [tool, setTool] = useState<Tool>("drag");
  const [heldDrag, setHeldDrag] = useState(false);
  const [broken, setBroken] = useState(false);
  const litRef = useRef(lit);
  const xrayRef = useRef(xray);
  const highlightRef = useRef(highlighted);
  const actions = useRef<(action: ViewerAction) => void>(() => undefined);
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
    lastDraw.current = { camera, floor };
    scene.current.draw(camera, width, tall, floor);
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
    if (samePick(found, lookedRef.current)) return;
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

  useEffect(() => {
    const element = canvas.current;
    if (!view || !element) return;
    const gl = element.getContext("webgl");
    if (!gl) return;
    let stopped = false;
    setBroken(false);
    void import("@/lib/schematicScene")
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
        made.setXray(xrayRef.current);
        made.setHighlight(highlightRef.current);
        scene.current = made;
        center.current = centerOf(bounds);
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

  function toggleXray() {
    const next = !xray;
    xrayRef.current = next;
    setXray(next);
    scene.current?.setXray(next);
    redraw();
  }

  function stepLayers(by: number) {
    const next = Math.max(1, Math.min(height, shownLayers + by));
    if (next !== shownLayers) showLayers(next);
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
    } else if (action === "xray") {
      toggleXray();
    } else if (action === "reset") {
      rig.reset();
    } else if (action === "layer-down") {
      stepLayers(-1);
    } else {
      stepLayers(1);
    }
  };

  useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      if (document.pointerLockElement || typingIn(event.target)) return;
      const action = viewerAction(event);
      if (!action) return;
      event.preventDefault();
      actions.current(action);
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  function capture() {
    const element = canvas.current;
    const made = scene.current;
    const last = lastDraw.current;
    if (!element || !made || !last) return;
    made.draw(last.camera, element.width, element.height, last.floor, true);
    const image = element.toDataURL("image/png");
    redraw();
    saveScreenshot(instance, captureName(name, new Date()), image).then(
      (file) => {
        setShot(true);
        window.clearTimeout(shotTimer.current);
        shotTimer.current = window.setTimeout(() => setShot(false), SHOT_MS);
        showSaved(SAVED_TITLE, file, {
          label: SHOW_LABEL,
          onClick: onOpenScreenshots,
        });
      },
      showFailure,
    );
  }

  useEffect(() => () => window.clearTimeout(shotTimer.current), []);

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
    const box = event.currentTarget.getBoundingClientRect();
    look(
      lastDraw.current.camera,
      event.clientX - box.left,
      event.clientY - box.top,
    );
    onHighlight(lookedRef.current?.name ?? null);
  }

  const hint = rig.locked
    ? HELD_HINTS[rig.mode]
    : picking
      ? PICK_HINT
      : HINTS[rig.mode];

  return (
    <div className="bg-background relative flex min-h-0 min-w-0 flex-1 overflow-hidden rounded-md ring-1 ring-white/8">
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
        <div className="bg-background/85 pointer-events-none absolute top-2 right-2 flex h-8 items-center gap-2 rounded-lg px-3 text-xs ring-1 ring-white/8">
          <span className="font-medium">
            {blockName(looked.name, view.names)}
          </span>
          <span className="text-muted-foreground tabular-nums">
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
            {MODES.map(({ id, label: mode, key, icon: Icon }) => (
              <Hint key={id} text={`${mode} (${key})`} side="bottom">
                <SegmentTab
                  value={id}
                  aria-label={mode}
                  className={ICON_TAB}
                  disabled={!ready}
                >
                  <Icon />
                </SegmentTab>
              </Hint>
            ))}
          </TabsList>
        </Tabs>
        <Tabs
          value={tool}
          className="contents"
          onValueChange={(next) => setTool(next as Tool)}
        >
          <TabsList
            aria-label="What a click does"
            className="bg-background/85 h-8 p-0.5 ring-1 ring-white/8"
          >
            {TOOLS.map(({ id, label: use, key, icon: Icon }) => (
              <Hint key={id} text={`${use} (${key})`} side="bottom">
                <SegmentTab
                  value={id}
                  aria-label={use}
                  className={ICON_TAB}
                  disabled={!ready || rig.mode !== "orbit"}
                >
                  <Icon />
                </SegmentTab>
              </Hint>
            ))}
          </TabsList>
        </Tabs>
        <span className="text-muted-foreground pointer-events-none text-xs">
          {hint}
        </span>
      </div>
      <div className="bg-background/85 absolute inset-x-3 bottom-3 flex h-10 items-center gap-3 rounded-lg pr-1.5 pl-3.5 ring-1 ring-white/8">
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
        <span className="mx-0.5 h-4 w-px bg-white/10" />
        <Hint text="Lighting (L)" side="top">
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label="Lighting"
            aria-pressed={lit}
            className={lit ? PRESSED_BUTTON : ICON_BUTTON}
            disabled={!ready}
            onClick={toggleSun}
          >
            <Sun />
          </Button>
        </Hint>
        <Hint text="X-ray (X)" side="top">
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label="X-ray"
            aria-pressed={xray}
            className={xray ? PRESSED_BUTTON : ICON_BUTTON}
            disabled={!ready}
            onClick={toggleXray}
          >
            <Eye />
          </Button>
        </Hint>
        <Hint text="Capture (C)" side="top">
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label="Capture"
            className={ICON_BUTTON}
            disabled={!ready}
            onClick={capture}
          >
            {shot ? <Check className="text-success" /> : <CameraIcon />}
          </Button>
        </Hint>
        <Hint text="Reset (R)" side="top">
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label="Reset"
            className={ICON_BUTTON}
            disabled={!ready}
            onClick={rig.reset}
          >
            <RotateCcw />
          </Button>
        </Hint>
      </div>
    </div>
  );
}
