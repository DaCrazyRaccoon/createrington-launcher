import { useEffect, useRef, type RefObject } from "react";

interface ViewerKeys {
  previous: (() => void) | null;
  next: (() => void) | null;
  close: () => void;
  layered: boolean;
}

const FOCUSABLE = "button:not([disabled]), [role=slider]";

function keepTabInside(dialog: HTMLElement, event: KeyboardEvent) {
  const focusable = Array.from(dialog.querySelectorAll<HTMLElement>(FOCUSABLE));
  const first = focusable[0];
  const last = focusable[focusable.length - 1];
  const active = document.activeElement;
  const inside = active instanceof Node && dialog.contains(active);
  if (!first || !last) {
    event.preventDefault();
    dialog.focus();
  } else if (event.shiftKey && (!inside || active === first)) {
    event.preventDefault();
    last.focus();
  } else if (!event.shiftKey && (!inside || active === last)) {
    event.preventDefault();
    first.focus();
  }
}

function isOnSlider(event: KeyboardEvent): boolean {
  return (
    event.target instanceof HTMLElement &&
    event.target.closest("[role=slider]") !== null
  );
}

export function useViewerKeys(
  dialog: RefObject<HTMLDivElement | null>,
  current: ViewerKeys,
) {
  const keys = useRef<ViewerKeys>({
    previous: null,
    next: null,
    close: current.close,
    layered: false,
  });

  useEffect(() => {
    keys.current = current;
  });

  useEffect(() => {
    dialog.current?.focus();
    function onKeyDown(event: KeyboardEvent) {
      const now = keys.current;
      if (
        document.pointerLockElement ||
        now.layered ||
        event.defaultPrevented
      ) {
        return;
      } else if (event.key === "Escape") {
        event.preventDefault();
        now.close();
      } else if (isOnSlider(event)) {
        return;
      } else if (event.key === "ArrowLeft" && now.previous) {
        event.preventDefault();
        now.previous();
      } else if (event.key === "ArrowRight" && now.next) {
        event.preventDefault();
        now.next();
      } else if (event.key === "Tab" && dialog.current) {
        keepTabInside(dialog.current, event);
      }
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [dialog]);
}
