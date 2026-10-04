export function keepOpenOnTitleBar(event: Event) {
  const pressed = event.target;
  if (pressed instanceof Element && pressed.closest("[data-title-bar]")) {
    event.preventDefault();
  }
}
