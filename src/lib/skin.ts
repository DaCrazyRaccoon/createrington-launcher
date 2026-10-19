const SEE_THROUGH_ALPHA = 128;

export function isLegacySkin(width: number, height: number): boolean {
  return height * 2 === width;
}

export function legacyHatIsDrawn(
  pixels: Uint8ClampedArray,
  width: number,
  height: number,
): boolean {
  for (let y = 0; y < height; y++) {
    for (let x = width / 2; x < width; x++) {
      if (pixels[(y * width + x) * 4 + 3] < SEE_THROUGH_ALPHA) {
        return true;
      }
    }
  }
  return false;
}
