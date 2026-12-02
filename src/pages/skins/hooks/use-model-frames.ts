import { useEffect, useRef, useState, type RefObject } from "react";
import { useLatest } from "@/hooks/use-latest";
import { isMotionReduced } from "@/lib/motion";
import { LIMBS, partsOf, SHEET_SIDE } from "@/lib/skin-model/parts";
import { pixelUnder } from "@/lib/skin-model/picking";
import {
  framingOf,
  handOf,
  rayThrough,
  spotOf,
  type Stance,
} from "@/lib/skin-model/pose";
import type { SkinRenderer } from "@/lib/skin-model/renderer";
import { shareLabel } from "@/lib/skin-model/viewport";
import { loadChunk } from "@/lib/ui-log";
import type { SkinEditorState } from "@/pages/skins/hooks/use-skin-editor";

const LONGEST_STEP_MS = 100;
const PULSE_MS = 260;
const TURNED = "var(--primary)";

export interface ModelRefs {
  holderRef: RefObject<HTMLDivElement | null>;
  canvasRef: RefObject<HTMLCanvasElement | null>;
  dotsRef: RefObject<(HTMLButtonElement | null)[]>;
  staleRef: RefObject<boolean>;
  insideRef: RefObject<boolean>;
}

function litCanvas(): HTMLCanvasElement {
  const canvas = document.createElement("canvas");
  canvas.width = SHEET_SIDE;
  canvas.height = SHEET_SIDE;
  return canvas;
}

export function stanceOf(editor: SkinEditorState): Stance {
  return {
    shown: editor.shown,
    layer: editor.layer,
    apart: editor.figure.apartNow(),
    aims: editor.figure.aimsNow(),
  };
}

export function useModelFrames(
  editor: SkinEditorState,
  { holderRef, canvasRef, dotsRef, staleRef, insideRef }: ModelRefs,
): boolean {
  const litStaleRef = useRef(true);
  const [lit] = useState(litCanvas);
  const [flat, setFlat] = useState(false);
  const { figure, changing } = editor;
  const latest = useLatest(editor);

  useEffect(() => {
    const context = lit.getContext("2d");
    if (!context) return;
    context.clearRect(0, 0, SHEET_SIDE, SHEET_SIDE);
    for (const [x, y] of changing) context.fillRect(x, y, 1, 1);
    litStaleRef.current = true;
  }, [lit, changing]);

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
      const box = holderRef.current;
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
      if (moved || resized || (glowing && !still)) staleRef.current = true;

      const camera = figure.cameraNow();
      const posed = figure.isPosed();
      const framed = figure.isInFrame();
      const label = shareLabel(camera.zoom);
      const telling = `${posed} ${framed} ${label}`;
      if (telling !== told) {
        told = telling;
        wanted.setPosed(posed);
        wanted.zoomed("model", { label, framed });
      }
      if (!staleRef.current) return;
      staleRef.current = false;

      if (shown !== wanted.sheet || shownRevision !== wanted.revision) {
        renderer.show(wanted.sheet);
        shown = wanted.sheet;
        shownRevision = wanted.revision;
      }
      if (litStaleRef.current) {
        renderer.light(lit);
        litStaleRef.current = false;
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
        const dot = dotsRef.current[part];
        const hand = handOf(parts[part], stance.aims[part], stance.apart);
        if (!dot || !hand) continue;
        const spot = spotOf(camera, aspect, hand);
        const ray = rayThrough(camera, aspect, spot);
        const under = pixelUnder(parts, stance, ray, wanted.pixels) !== null;
        const left = ((spot[0] + 1) / 2) * box.clientWidth;
        const top = ((1 - spot[1]) / 2) * box.clientHeight;
        dot.hidden = !wanted.shown.has(part);
        dot.style.transform = `translate(${left.toFixed(1)}px, ${top.toFixed(1)}px)`;
        dot.style.opacity = !insideRef.current ? "0" : under ? "0.4" : "1";
        dot.style.backgroundColor = figure.isTurned(part) ? TURNED : "";
      }
    };

    loadChunk(() => import("@/lib/skin-model/renderer"))
      .then(({ createSkinRenderer }) => {
        if (gone || !canvasRef.current) return;
        renderer = createSkinRenderer(canvasRef.current);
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
  }, [latest, figure, lit, holderRef, canvasRef, dotsRef, staleRef, insideRef]);

  return flat;
}
