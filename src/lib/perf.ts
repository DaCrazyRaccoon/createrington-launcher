const MAIN_RENDERED = "main-rendered";

export function markMainRendered(): void {
  if (performance.getEntriesByName(MAIN_RENDERED).length > 0) return;
  performance.mark(MAIN_RENDERED);
}
