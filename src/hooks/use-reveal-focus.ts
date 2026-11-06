import { useEffect, useRef, type RefObject } from "react";

export function useRevealFocus(
  shown: boolean,
): [RefObject<HTMLInputElement | null>, (shown: boolean) => void] {
  const ref = useRef<HTMLInputElement>(null);
  const focusing = useRef(false);

  useEffect(() => {
    const field = ref.current;
    if (!shown || !focusing.current || !field) return;
    focusing.current = false;
    const frame = requestAnimationFrame(() => {
      field.focus();
      field.setSelectionRange(field.value.length, field.value.length);
    });
    return () => cancelAnimationFrame(frame);
  }, [shown]);

  return [
    ref,
    (next) => {
      focusing.current = next;
    },
  ];
}
