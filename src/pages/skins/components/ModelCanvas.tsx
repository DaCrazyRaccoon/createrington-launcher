import {
  useEffect,
  useRef,
  useState,
  type PointerEvent,
  type WheelEvent,
} from "react";
import { Button, cn } from "@createrington/ui";
import { RotateCcw, Ungroup } from "lucide-react";
import { useLatest } from "@/hooks/use-latest";
import { isMotionReduced } from "@/lib/motion";
import { EDITOR_KEYS, RESET_LABEL } from "@/lib/skin-model/editorKeys";
import { PART_NAMES, type Point } from "@/lib/skin-model/paint";
import { LIMBS, PART_COUNT, partsOf, SHEET_SIDE } from "@/lib/skin-model/parts";
import { pixelUnder } from "@/lib/skin-model/picking";
import {
  aimUnder,
  framingOf,
  handOf,
  rayThrough,
  spotOf,
  type Spot,
  type Stance,
} from "@/lib/skin-model/pose";
import type { SkinRenderer } from "@/lib/skin-model/renderer";
import { loadChunk } from "@/lib/uiLog";
import { Hint } from "@/components/ui/hint";
import { IconButton } from "@/components/ui/icon-button";
import { PartFigure } from "@/pages/skins/components/PartFigure";
import { SkinFigure } from "@/pages/skins/components/SkinFigure";
import type { SkinEditorState } from "@/pages/skins/hooks/use-skin-editor";

const TURN_PER_PIXEL = 0.012;
const ZOOM_PER_NOTCH = 0.0015;
const LONGEST_STEP_MS = 100;
const PULSE_MS = 260;
const SAMPLE_EVERY_PX = 2;
const DRAG_FROM_PX = 3;
const DIMMED = 0.3;
const FLOATING = "border-border bg-background size-7 border";
const TURNED = "var(--primary)";
const HELD = { cursor: "grabbing" };
const DOT_PLACE = { margin: "-7px 0 0 -7px" };
const FIGURE_PLACE = { left: 12, bottom: 12 };

type Drag =
  | { kind: "turn"; x: number; y: number; yaw: number; pitch: number }
  | { kind: "move"; spot: Spot }
  | { kind: "paint"; x: number; y: number };

interface Grab {
  part: number;
  x: number;
  y: number;
  moved: boolean;
}

interface ModelCanvasProps {
  editor: SkinEditorState;
  moving: boolean;
  large: boolean;
}

function litCanvas(): HTMLCanvasElement {
  const canvas = document.createElement("canvas");
  canvas.width = SHEET_SIDE;
  canvas.height = SHEET_SIDE;
  return canvas;
}

function partLabel(editor: SkinEditorState, part: number): string {
  return editor.shown.size === 1 && editor.shown.has(part)
    ? "Show the whole player"
    : `Show only the ${PART_NAMES[part].toLowerCase()}`;
}

function stanceOf(editor: SkinEditorState): Stance {
  return {
    shown: editor.shown,
    layer: editor.layer,
    apart: editor.figure.apartNow(),
    aims: editor.figure.aimsNow(),
  };
}

export function ModelCanvas({ editor, moving, large }: ModelCanvasProps) {
  const holder = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const dots = useRef<(HTMLButtonElement | null)[]>([]);
  const drag = useRef<Drag | null>(null);
  const grab = useRef<Grab | null>(null);
  const stale = useRef(true);
  const litStale = useRef(true);
  const inside = useRef(false);
  const [lit] = useState(litCanvas);
  const [flat, setFlat] = useState(false);
  const [aimed, setAimed] = useState(false);
  const [held, setHeld] = useState(false);
  const { figure, register, changing } = editor;
  const latest = useLatest(editor);

  useEffect(() => {
    stale.current = true;
  });

  useEffect(() => {
    const context = lit.getContext("2d");
    if (!context) return;
    context.clearRect(0, 0, SHEET_SIDE, SHEET_SIDE);
    for (const [x, y] of changing) context.fillRect(x, y, 1, 1);
    litStale.current = true;
  }, [lit, changing]);

  useEffect(() => {
    register("model", {
      zoomBy(factor) {
        figure.zoomAbout(factor, [0, 0]);
        stale.current = true;
      },
      frame() {
        figure.reframe();
        stale.current = true;
      },
    });
    return () => register("model", null);
  }, [register, figure]);

  useEffect(() => {
    let frame = 0;
    let gone = false;
    let renderer: SkinRenderer | null = null;
    let shown: HTMLCanvasElement | null = null;
    let shownRevision = -1;
    let before = performance.now();
    let told = "";

    const loop = (now: number) => {
      frame = requestAnimationFrame(loop);
      const passed = Math.min(LONGEST_STEP_MS, now - before);
      before = now;
      const box = holder.current;
      const wanted = latest.current;
      if (!renderer || !box) return;
      const ratio = window.devicePixelRatio || 1;
      const width = Math.round(box.clientWidth * ratio);
      const height = Math.round(box.clientHeight * ratio);
      if (width === 0 || height === 0) return;
      const aspect = width / height;
      const parts = partsOf(wanted.variant);
      const still = isMotionReduced();
      const moved = figure.advance(
        framingOf(parts, wanted.shown, wanted.apart ? 1 : 0, aspect),
        wanted.apart,
        passed,
        still,
      );
      const glowing = wanted.changing.length > 0;
      const resized =
        renderer.canvas.width !== width || renderer.canvas.height !== height;
      if (moved || resized || (glowing && !still)) stale.current = true;

      const camera = figure.cameraNow();
      const posed = figure.isPosed();
      const framed = figure.isInFrame();
      const label = `${Math.round(camera.zoom * 100)}%`;
      const telling = `${posed} ${framed} ${label}`;
      if (telling !== told) {
        told = telling;
        wanted.setPosed(posed);
        wanted.zoomed("model", { label, framed });
      }
      if (!stale.current) return;
      stale.current = false;

      if (shown !== wanted.sheet || shownRevision !== wanted.revision) {
        renderer.show(wanted.sheet);
        shown = wanted.sheet;
        shownRevision = wanted.revision;
      }
      if (litStale.current) {
        renderer.light(lit);
        litStale.current = false;
      }
      const stance = stanceOf(wanted);
      const pulse = still ? 0.5 : 0.5 + 0.5 * Math.sin(now / PULSE_MS);
      renderer.draw(
        wanted.variant,
        { ...camera, outer: true, flat: false },
        width,
        height,
        {
          stance,
          centre: camera.centre,
          fit: camera.fit,
          pan: camera.pan,
          marks: wanted.marks,
          glow: glowing ? 0.3 + 0.3 * pulse : 0,
        },
      );

      for (const part of LIMBS) {
        const dot = dots.current[part];
        const hand = handOf(parts[part], stance.aims[part], stance.apart);
        if (!dot || !hand) continue;
        const spot = spotOf(camera, aspect, hand);
        const ray = rayThrough(camera, aspect, spot);
        const under = pixelUnder(parts, stance, ray, wanted.pixels) !== null;
        const left = ((spot[0] + 1) / 2) * box.clientWidth;
        const top = ((1 - spot[1]) / 2) * box.clientHeight;
        dot.hidden = !wanted.shown.has(part);
        dot.style.transform = `translate(${left.toFixed(1)}px, ${top.toFixed(1)}px)`;
        dot.style.opacity = !inside.current ? "0" : under ? "0.4" : "1";
        dot.style.backgroundColor = figure.isTurned(part) ? TURNED : "";
      }
    };

    loadChunk(() => import("@/lib/skin-model/renderer"))
      .then(({ createSkinRenderer }) => {
        if (gone || !canvas.current) return;
        renderer = createSkinRenderer(canvas.current);
        if (!renderer) {
          setFlat(true);
          return;
        }
        frame = requestAnimationFrame(loop);
      })
      .catch(() => setFlat(true));

    return () => {
      gone = true;
      cancelAnimationFrame(frame);
      renderer?.dispose();
    };
  }, [latest, figure, lit]);

  function spotAt(event: { clientX: number; clientY: number }): Spot {
    const box = holder.current?.getBoundingClientRect();
    if (!box || box.width === 0 || box.height === 0) return [0, 0];
    return [
      ((event.clientX - box.left) / box.width) * 2 - 1,
      1 - ((event.clientY - box.top) / box.height) * 2,
    ];
  }

  function aspectNow(): number {
    const box = holder.current;
    return box && box.clientHeight > 0 ? box.clientWidth / box.clientHeight : 1;
  }

  function pixelAt(event: { clientX: number; clientY: number }): Point | null {
    const hit = pixelUnder(
      partsOf(editor.variant),
      stanceOf(editor),
      rayThrough(figure.cameraNow(), aspectNow(), spotAt(event)),
      editor.pixels,
    );
    return hit ? [hit.x, hit.y] : null;
  }

  function press(event: PointerEvent<HTMLCanvasElement>) {
    event.currentTarget.setPointerCapture(event.pointerId);
    if (event.button === 1 || (event.button === 0 && moving)) {
      drag.current = { kind: "move", spot: spotAt(event) };
      setHeld(true);
      return;
    }
    const pixel = event.button === 0 ? pixelAt(event) : null;
    if (pixel) {
      drag.current = { kind: "paint", x: event.clientX, y: event.clientY };
      editor.press(pixel, event.altKey);
      return;
    }
    const { yaw, pitch } = figure.cameraNow();
    figure.turnTo(yaw, pitch);
    setHeld(true);
    drag.current = {
      kind: "turn",
      x: event.clientX,
      y: event.clientY,
      yaw,
      pitch,
    };
  }

  function move(event: PointerEvent<HTMLCanvasElement>) {
    const held = drag.current;
    if (held?.kind === "turn") {
      figure.turnTo(
        held.yaw + (event.clientX - held.x) * TURN_PER_PIXEL,
        held.pitch + (event.clientY - held.y) * TURN_PER_PIXEL,
      );
      stale.current = true;
      return;
    }
    if (held?.kind === "move") {
      const spot = spotAt(event);
      figure.moveBy(spot[0] - held.spot[0], spot[1] - held.spot[1]);
      held.spot = spot;
      stale.current = true;
      return;
    }
    if (held?.kind === "paint") {
      const far = Math.hypot(event.clientX - held.x, event.clientY - held.y);
      const steps = Math.max(1, Math.ceil(far / SAMPLE_EVERY_PX));
      for (let step = 1; step <= steps; step++) {
        const pixel = pixelAt({
          clientX: held.x + ((event.clientX - held.x) * step) / steps,
          clientY: held.y + ((event.clientY - held.y) * step) / steps,
        });
        if (pixel) editor.drag(null, pixel);
      }
      held.x = event.clientX;
      held.y = event.clientY;
    }
    const pixel = pixelAt(event);
    editor.setHover(pixel);
    setAimed(pixel !== null);
  }

  function release() {
    if (drag.current?.kind === "paint") editor.release();
    drag.current = null;
    setHeld(false);
  }

  function wheel(event: WheelEvent<HTMLCanvasElement>) {
    figure.zoomAbout(Math.exp(-event.deltaY * ZOOM_PER_NOTCH), spotAt(event));
    stale.current = true;
  }

  function pull(part: number, event: PointerEvent<HTMLButtonElement>) {
    const held = grab.current;
    if (!held || held.part !== part) return;
    const far = Math.hypot(event.clientX - held.x, event.clientY - held.y);
    if (!held.moved && far < DRAG_FROM_PX) return;
    held.moved = true;
    figure.aim(
      part,
      aimUnder(
        partsOf(editor.variant)[part],
        figure.apartNow(),
        rayThrough(figure.cameraNow(), aspectNow(), spotAt(event)),
        figure.aimsNow()[part],
      ),
    );
    stale.current = true;
  }

  function drop(part: number, event: PointerEvent<HTMLButtonElement>) {
    const held = grab.current;
    grab.current = null;
    if (!held || held.part !== part || held.moved || event.button !== 0) return;
    const pixel = pixelAt(event);
    if (!pixel) return;
    editor.press(pixel, event.altKey);
    editor.release();
  }

  return (
    <div
      ref={holder}
      tabIndex={-1}
      className="relative min-h-0 flex-1 touch-none overflow-hidden outline-none"
      onPointerEnter={() => {
        inside.current = true;
        stale.current = true;
        editor.setOver("model");
      }}
      onPointerLeave={() => {
        inside.current = false;
        stale.current = true;
        editor.setHover(null);
        editor.setOver(null);
      }}
      onContextMenu={(event) => event.preventDefault()}
    >
      {flat ? (
        <SkinFigure
          sheet={editor.sheet}
          variant={editor.variant}
          turned={false}
          className="inset-y-[7%]"
        />
      ) : (
        <canvas
          ref={canvas}
          role="img"
          aria-label="The skin on a player, to paint on"
          className={cn(
            "absolute inset-0 size-full",
            aimed && !moving
              ? "cursor-crosshair"
              : "cursor-grab active:cursor-grabbing",
          )}
          style={held ? HELD : undefined}
          onPointerDown={press}
          onPointerMove={move}
          onPointerUp={release}
          onPointerCancel={release}
          onPointerLeave={() => editor.setHover(null)}
          onWheel={wheel}
        />
      )}
      {!flat &&
        LIMBS.map((part) => (
          <button
            key={part}
            ref={(dot) => {
              dots.current[part] = dot;
            }}
            type="button"
            aria-label={`Turn the ${PART_NAMES[part].toLowerCase()}`}
            className="border-primary bg-background focus-ring absolute top-0 left-0 size-3.5 cursor-grab rounded-full border-2 opacity-0 transition-opacity outline-none"
            style={DOT_PLACE}
            onPointerDown={(event) => {
              event.currentTarget.setPointerCapture(event.pointerId);
              grab.current = {
                part,
                x: event.clientX,
                y: event.clientY,
                moved: false,
              };
            }}
            onPointerMove={(event) => pull(part, event)}
            onPointerUp={(event) => drop(part, event)}
            onPointerCancel={() => {
              grab.current = null;
            }}
          />
        ))}
      <div className="absolute top-2 left-2 flex gap-1.5">
        <Hint
          text={EDITOR_KEYS.apart.label}
          keys={EDITOR_KEYS.apart.keys}
          side="right"
        >
          <IconButton
            label={EDITOR_KEYS.apart.label}
            pressed={editor.apart}
            className={FLOATING}
            onClick={editor.toggleApart}
          >
            <Ungroup />
          </IconButton>
        </Hint>
        {editor.posed && (
          <Hint text={RESET_LABEL} side="right">
            <IconButton
              label={RESET_LABEL}
              className={FLOATING}
              onClick={() => {
                figure.putBack();
                stale.current = true;
                holder.current?.focus();
              }}
            >
              <RotateCcw />
            </IconButton>
          </Hint>
        )}
      </div>
      <div className="absolute flex items-end gap-2.5" style={FIGURE_PLACE}>
        <PartFigure
          sheet={editor.sheet}
          revision={editor.revision}
          variant={editor.variant}
          lit={editor.shown}
          dimmed={DIMMED}
          className={large ? "w-16" : "w-12"}
          labelOf={(part) => partLabel(editor, part)}
          onPick={editor.showPart}
        />
        {editor.shown.size < PART_COUNT && (
          <Button
            variant="outline"
            className="bg-background h-6 px-2 text-xs"
            onClick={() => {
              editor.showAll();
              holder.current?.focus();
            }}
          >
            Show all
          </Button>
        )}
      </div>
    </div>
  );
}
