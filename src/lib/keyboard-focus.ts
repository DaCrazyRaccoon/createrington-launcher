const ATTRIBUTE = "data-keyboard";

function movesFocus(event: KeyboardEvent): boolean {
  if (event.altKey || event.ctrlKey || event.metaKey) return false;
  return event.key === "Tab" || event.key.startsWith("Arrow");
}

function mark(event: KeyboardEvent) {
  if (movesFocus(event)) document.documentElement.setAttribute(ATTRIBUTE, "");
}

function unmark() {
  document.documentElement.removeAttribute(ATTRIBUTE);
}

export function followKeyboardFocus(): () => void {
  document.addEventListener("keydown", mark, true);
  document.addEventListener("pointerdown", unmark, true);
  return () => {
    document.removeEventListener("keydown", mark, true);
    document.removeEventListener("pointerdown", unmark, true);
    unmark();
  };
}

export function isFocusByKeyboard(): boolean {
  return document.documentElement.hasAttribute(ATTRIBUTE);
}
