import { i18n } from "@lingui/core";
import { t } from "@lingui/core/macro";
import {
  useEffect,
  useRef,
  useState,
  type PointerEvent,
  type WheelEvent,
} from "react";
import { Button, cn } from "@createrington/ui";
import { RotateCcw, Ungroup } from "lucide-react";
import { EDITOR_KEYS, RESET_LABEL } from "@/lib/skin-model/editor-keys";
import type { Point } from "@/lib/skin-model/paint";
import { showOnlyLabel, turnLabel } from "@/lib/skin-model/paint-labels";
import { LIMBS, PART_COUNT, partsOf } from "@/lib/skin-model/parts";
import { pixelUnder } from "@/lib/skin-model/picking";
import { aimUnder, rayThrough, type Spot } from "@/lib/skin-model/pose";
import { Hint } from "@/components/ui/hint";
import { IconButton } from "@/components/ui/icon-button";
import { PartFigure } from "@/pages/skins/components/part-figure";
import { SkinFigure } from "@/pages/skins/components/skin-figure";
import { stanceOf, useModelFrames } from "@/pages/skins/hooks/use-model-frames";
import type { SkinEditorState } from "@/pages/skins/hooks/use-skin-editor";

const TURN_PER_PIXEL = 0.012;
const ZOOM_PER_NOTCH = 0.0015;
const SAMPLE_EVERY_PX = 2;
const DRAG_FROM_PX = 3;
const DIMMED = 0.3;
const FLOATING = "border-border bg-background size-7 border";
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

function partLabel(editor: SkinEditorState, part: number): string {
  return editor.shown.size === 1 && editor.shown.has(part)
    ? t`Show the whole player`
    : showOnlyLabel(part);
}

export function ModelCanvas({ editor, moving, large }: ModelCanvasProps) {
  const holder = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const dots = useRef<(HTMLButtonElement | null)[]>([]);
  const drag = useRef<Drag | null>(null);
  const grab = useRef<Grab | null>(null);
  const stale = useRef(true);
  const inside = useRef(false);
  const [aimed, setAimed] = useState(false);
  const [held, setHeld] = useState(false);
  const { figure, register } = editor;
  const flat = useModelFrames(editor, {
    holderRef: holder,
    canvasRef: canvas,
    dotsRef: dots,
    staleRef: stale,
    insideRef: inside,
  });

  useEffect(() => {
    stale.current = true;
  });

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
          aria-label={t`The skin on a player, to paint on`}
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
            aria-label={turnLabel(part)}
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
          text={i18n._(EDITOR_KEYS.apart.label)}
          keys={EDITOR_KEYS.apart.keys}
          side="right"
        >
          <IconButton
            label={i18n._(EDITOR_KEYS.apart.label)}
            pressed={editor.apart}
            className={FLOATING}
            onClick={editor.toggleApart}
          >
            <Ungroup />
          </IconButton>
        </Hint>
        {editor.posed && (
          <Hint text={i18n._(RESET_LABEL)} side="right">
            <IconButton
              label={i18n._(RESET_LABEL)}
              className={FLOATING}
              onClick={() => {
                figure.putBack();
                stale.current = true;
                // The button goes with the click: with no focus in the editor its keys stop.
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
              // The button goes with the click: with no focus in the editor its keys stop.
              holder.current?.focus();
            }}
          >
            {t`Show all`}
          </Button>
        )}
      </div>
    </div>
  );
}
