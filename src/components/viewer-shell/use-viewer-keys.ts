import { useEffect, type RefObject } from "react";
import { keyRoute, type CanvasKeys } from "@/lib/viewer-keys";
import { useLatest } from "@/hooks/use-latest";

interface ViewerKeys {
  previous: (() => void) | null;
  next: (() => void) | null;
  close: () => void;
  layered: boolean;
  canvas?: RefObject<CanvasKeys | null>;
}

const FOCUSABLE =
  "button:not([disabled]), input:not([disabled]), [role=slider]";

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

export function useViewerKeys(
  dialog: RefObject<HTMLDivElement | null>,
  current: ViewerKeys,
) {
  const keys = useLatest(current);
  const hasPrevious = current.previous !== null;
  const hasNext = current.next !== null;

  useEffect(() => {
    dialog.current?.focus();
    function onKey(event: KeyboardEvent) {
      const now = keys.current;
      const canvas = now.canvas?.current ?? null;
      const route = keyRoute(event, {
        locked: canvas?.holdsPointer() ?? false,
        letGoJustNow: canvas?.letGoJustNow() ?? false,
        layered: now.layered,
        acts: canvas !== null,
        previous: now.previous !== null,
        next: now.next !== null,
      });
      if (route.to === "nothing") return;
      if (route.to === "let-go") {
        document.exitPointerLock();
      } else if (route.to === "tab") {
        if (dialog.current) keepTabInside(dialog.current, event);
      } else {
        event.preventDefault();
        if (route.to === "move") {
          canvas?.move(event.code, event.type === "keydown");
        } else if (route.to === "action") {
          canvas?.act(route.action);
        } else if (route.to === "close") {
          now.close();
        } else if (route.to === "previous") {
          now.previous?.();
        } else {
          now.next?.();
        }
      }
    }
    window.addEventListener("keydown", onKey);
    window.addEventListener("keyup", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("keyup", onKey);
    };
  }, [dialog, keys]);

  useEffect(() => {
    const active = document.activeElement;
    const inside = active instanceof Node && dialog.current?.contains(active);
    if (!inside) dialog.current?.focus();
  }, [dialog, hasPrevious, hasNext]);
}
