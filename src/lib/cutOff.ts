export function isCutOff(text: HTMLElement | null): boolean {
  return text !== null && text.scrollWidth > text.clientWidth;
}
