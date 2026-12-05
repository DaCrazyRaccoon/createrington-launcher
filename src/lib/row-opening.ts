import type { KeyboardEvent, MouseEvent } from "react";

const CONTROLS =
  "button, a, input, select, textarea, [role=menuitem], [role=checkbox], [data-row-action]";

interface RowOpening {
  onClick: (event: MouseEvent<HTMLElement>) => void;
  onKeyDown: (event: KeyboardEvent<HTMLElement>) => void;
}

export function rowOpening(onOpen: () => void): RowOpening {
  return {
    onClick(event) {
      const target = event.target as Element;
      if (!event.currentTarget.contains(target)) return;
      if (target.closest(CONTROLS)) return;
      onOpen();
    },
    onKeyDown(event) {
      if (event.target !== event.currentTarget) return;
      if (event.key !== "Enter" && event.key !== " ") return;
      event.preventDefault();
      onOpen();
    },
  };
}
