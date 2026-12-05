import { useEffect, useRef, useState, type RefObject } from "react";
import { t } from "@lingui/core/macro";
import type { Camera } from "@/lib/schematic/camera";
import type { Scene } from "@/lib/schematic/scene";
import { captureName, saveScreenshot } from "@/lib/screenshots";
import { showFailure, showSaved } from "@/components/toasts/show";

export interface LastDraw {
  camera: Camera;
  floor: boolean;
}

interface SchematicCaptureOptions {
  canvas: RefObject<HTMLCanvasElement | null>;
  scene: RefObject<Scene | null>;
  lastDraw: RefObject<LastDraw | null>;
  redraw: () => void;
  instance: string;
  name: string;
  onOpenScreenshots?: () => void;
}

const SHOT_MS = 1500;

export function useSchematicCapture({
  canvas,
  scene,
  lastDraw,
  redraw,
  instance,
  name,
  onOpenScreenshots,
}: SchematicCaptureOptions) {
  const shotTimer = useRef(0);
  const [shot, setShot] = useState(false);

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
        showSaved(
          t`Saved to Screenshots`,
          file,
          onOpenScreenshots && {
            label: t({
              message: "Show",
              comment: "Button in a toast: opens the saved screenshot",
            }),
            onClick: onOpenScreenshots,
          },
        );
      },
      showFailure,
    );
  }

  useEffect(() => () => window.clearTimeout(shotTimer.current), []);

  return { shot, capture };
}
