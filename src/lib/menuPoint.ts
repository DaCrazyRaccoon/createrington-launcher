import type { MouseEvent } from "react";

export interface MenuPoint {
  x: number;
  y: number;
}

const KEYBOARD_INSET = 8;

export function menuPointOf(event: MouseEvent<Element>): MenuPoint {
  event.preventDefault();
  if (event.clientX !== 0 || event.clientY !== 0) {
    return { x: event.clientX, y: event.clientY };
  }
  const box = event.currentTarget.getBoundingClientRect();
  return { x: box.left + KEYBOARD_INSET, y: box.bottom };
}
