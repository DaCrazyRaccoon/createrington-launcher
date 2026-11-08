import { useLayoutEffect, useRef, useState, type RefObject } from "react";

export interface ScrollEdges {
  above: boolean;
  below: boolean;
}

const NONE: ScrollEdges = { above: false, below: false };
const SLACK_PX = 1;

export function useScrollEdges<T extends HTMLElement>(): [
  RefObject<T | null>,
  ScrollEdges,
] {
  const area = useRef<T>(null);
  const [edges, setEdges] = useState<ScrollEdges>(NONE);

  useLayoutEffect(() => {
    const element = area.current;
    if (!element) return;
    const measure = () => {
      const above = element.scrollTop > SLACK_PX;
      const below =
        element.scrollTop + element.clientHeight <
        element.scrollHeight - SLACK_PX;
      setEdges((now) =>
        now.above === above && now.below === below ? now : { above, below },
      );
    };
    measure();
    const resized = new ResizeObserver(measure);
    resized.observe(element);
    for (const child of element.children) resized.observe(child);
    element.addEventListener("scroll", measure, { passive: true });
    return () => {
      resized.disconnect();
      element.removeEventListener("scroll", measure);
    };
  });

  return [area, edges];
}
