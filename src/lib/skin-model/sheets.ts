import type { SkinVariant } from "../generated/SkinVariant";
import { loadChunk } from "../ui-log";
import {
  FIGURE,
  frontOf,
  partsOf,
  SHEET_SIDE,
  standingOf,
  VIEW,
} from "./parts";
import type { SkinRenderer } from "./renderer";
import { isSheetSize, wholeSheetOf } from "./sheet";

const loading = new Map<string, Promise<HTMLCanvasElement>>();
let turner: Promise<SkinRenderer | null> | null = null;

function sheetOfImage(image: HTMLImageElement): HTMLCanvasElement {
  const { naturalWidth: width, naturalHeight: height } = image;
  if (!isSheetSize(width, height)) {
    throw new Error(`a skin of ${width} by ${height} cannot be shown`);
  }
  const sheet = document.createElement("canvas");
  sheet.width = SHEET_SIDE;
  sheet.height = SHEET_SIDE;
  const context = sheet.getContext("2d", { willReadFrequently: true });
  if (!context) throw new Error("the skin could not be drawn");
  context.drawImage(image, 0, 0);
  if (height !== SHEET_SIDE) {
    const read = context.getImageData(0, 0, width, height);
    const whole = new ImageData(SHEET_SIDE, SHEET_SIDE);
    whole.data.set(wholeSheetOf(read.data, height));
    context.clearRect(0, 0, SHEET_SIDE, SHEET_SIDE);
    context.putImageData(whole, 0, 0);
  }
  return sheet;
}

export function loadSheet(url: string): Promise<HTMLCanvasElement> {
  const known = loading.get(url);
  if (known) return known;
  const asked = new Promise<HTMLCanvasElement>((resolve, reject) => {
    const image = new Image();
    image.crossOrigin = "anonymous";
    image.onload = () => {
      try {
        resolve(sheetOfImage(image));
      } catch (error) {
        reject(error instanceof Error ? error : new Error(String(error)));
      }
    };
    image.onerror = () => reject(new Error("the skin could not be loaded"));
    image.src = url;
  });
  loading.set(url, asked);
  asked.catch(() => loading.delete(url));
  return asked;
}

export function pixelsOf(sheet: HTMLCanvasElement): Uint8ClampedArray {
  const context = sheet.getContext("2d", { willReadFrequently: true });
  if (!context) throw new Error("the skin could not be read");
  const { data } = context.getImageData(0, 0, SHEET_SIDE, SHEET_SIDE);
  return new Uint8ClampedArray(data);
}

export function sheetOf(pixels: Uint8ClampedArray): HTMLCanvasElement {
  const sheet = document.createElement("canvas");
  sheet.width = SHEET_SIDE;
  sheet.height = SHEET_SIDE;
  const context = sheet.getContext("2d");
  if (!context) return sheet;
  const image = context.createImageData(SHEET_SIDE, SHEET_SIDE);
  image.data.set(pixels);
  context.putImageData(image, 0, 0);
  return sheet;
}

export function drawFront(
  canvas: HTMLCanvasElement,
  sheet: HTMLCanvasElement,
  variant: SkinVariant,
): void {
  const context = canvas.getContext("2d");
  if (!context) return;
  const scale = canvas.height / VIEW.height;
  context.clearRect(0, 0, canvas.width, canvas.height);
  context.imageSmoothingEnabled = false;
  for (const { from, to } of frontOf(variant)) {
    context.drawImage(
      sheet,
      ...from,
      to[0] * scale,
      to[1] * scale,
      to[2] * scale,
      to[3] * scale,
    );
  }
}

export function drawParts(
  canvas: HTMLCanvasElement,
  sheet: HTMLCanvasElement,
  variant: SkinVariant,
  lit: ReadonlySet<number>,
  dimmed: number,
): void {
  const context = canvas.getContext("2d");
  if (!context) return;
  const parts = partsOf(variant);
  context.clearRect(0, 0, FIGURE.width, FIGURE.height);
  context.imageSmoothingEnabled = false;
  standingOf(variant).forEach(([x, y, width, height], index) => {
    const part = parts[index];
    context.globalAlpha = lit.has(index) ? 1 : dimmed;
    for (const outer of [false, true]) {
      context.drawImage(
        sheet,
        (outer ? part.outerU : part.u) + part.d,
        (outer ? part.outerV : part.v) + part.d,
        width,
        height,
        x,
        y,
        width,
        height,
      );
    }
  });
  context.globalAlpha = 1;
}

export function turnerNow(): Promise<SkinRenderer | null> {
  turner ??= loadChunk(() => import("./renderer"))
    .then(({ createSkinRenderer }) => createSkinRenderer())
    .catch(() => null);
  return turner;
}

export function fitToScreen(canvas: HTMLCanvasElement): void {
  const ratio = window.devicePixelRatio || 1;
  const height = Math.max(1, Math.round(canvas.clientHeight * ratio));
  const width = Math.round((height * VIEW.width) / VIEW.height);
  if (canvas.width !== width || canvas.height !== height) {
    canvas.width = width;
    canvas.height = height;
  }
}

export function drawTurned(
  canvas: HTMLCanvasElement,
  turner: SkinRenderer,
  sheet: HTMLCanvasElement,
  variant: SkinVariant,
  yaw: number,
): void {
  turner.show(sheet);
  turner.draw(
    variant,
    { yaw, pitch: 0, zoom: 1, outer: true, flat: true },
    canvas.width,
    canvas.height,
  );
  const context = canvas.getContext("2d");
  context?.clearRect(0, 0, canvas.width, canvas.height);
  context?.drawImage(turner.canvas, 0, 0);
}
