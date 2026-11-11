const ANIMATED = /\.(?:gif|webp)$/i;
const NAMES_ANIMATED = /\.(?:gif|webp)/i;

export function mayMove(src: string, base: string): boolean {
  if (!NAMES_ANIMATED.test(src)) return false;
  let url: URL;
  try {
    url = new URL(src, base);
  } catch {
    return false;
  }
  return [url.pathname, url.searchParams.get("entry") ?? ""].some((name) =>
    ANIMATED.test(name),
  );
}
