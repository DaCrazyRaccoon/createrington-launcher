import { legacyHatIsDrawn } from "../skin";
import { SHEET_SIDE } from "./parts";

const LEGACY_HEIGHT = 32;
const CHANNELS = 4;
const HAT: Area = [32, 0, 32, 16];

type Area = [x: number, y: number, width: number, height: number];

const MIRRORED: [from: Area, toX: number, toY: number][] = [
  [[4, 16, 4, 4], 20, 48],
  [[8, 16, 4, 4], 24, 48],
  [[0, 20, 4, 12], 24, 52],
  [[4, 20, 4, 12], 20, 52],
  [[8, 20, 4, 12], 16, 52],
  [[12, 20, 4, 12], 28, 52],
  [[44, 16, 4, 4], 36, 48],
  [[48, 16, 4, 4], 40, 48],
  [[40, 20, 4, 12], 40, 52],
  [[44, 20, 4, 12], 36, 52],
  [[48, 20, 4, 12], 32, 52],
  [[52, 20, 4, 12], 44, 52],
];

export function isSheetSize(width: number, height: number): boolean {
  return (
    width === SHEET_SIDE && (height === SHEET_SIDE || height === LEGACY_HEIGHT)
  );
}

export function wholeSheetOf(
  pixels: Uint8ClampedArray,
  height: number,
): Uint8ClampedArray {
  if (height === SHEET_SIDE) return pixels;
  const whole = new Uint8ClampedArray(SHEET_SIDE * SHEET_SIDE * CHANNELS);
  whole.set(pixels.subarray(0, SHEET_SIDE * LEGACY_HEIGHT * CHANNELS));
  if (!legacyHatIsDrawn(pixels, SHEET_SIDE, LEGACY_HEIGHT)) {
    const [left, top, width, rows] = HAT;
    for (let y = top; y < top + rows; y++) {
      const start = (y * SHEET_SIDE + left) * CHANNELS;
      whole.fill(0, start, start + width * CHANNELS);
    }
  }
  for (const [[fromX, fromY, width, rows], toX, toY] of MIRRORED) {
    for (let y = 0; y < rows; y++) {
      for (let x = 0; x < width; x++) {
        const from = ((fromY + y) * SHEET_SIDE + fromX + x) * CHANNELS;
        const to = ((toY + y) * SHEET_SIDE + toX + (width - 1 - x)) * CHANNELS;
        whole.set(pixels.subarray(from, from + CHANNELS), to);
      }
    }
  }
  return whole;
}
