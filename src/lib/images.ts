const ANIMATED = /\.(?:gif|webp)$/i;
const DATA_URL = /^data:([^;,]+);base64,(.*)$/s;

export function bytesOfDataUrl(url: string): {
  type: string;
  bytes: Uint8Array<ArrayBuffer>;
} {
  const match = DATA_URL.exec(url);
  if (!match) throw new Error("not a base64 data URL");
  const text = atob(match[2]);
  const bytes = new Uint8Array(text.length);
  for (let at = 0; at < text.length; at++) bytes[at] = text.charCodeAt(at);
  return { type: match[1], bytes };
}

export function objectUrlOf(dataUrl: string): string {
  const { type, bytes } = bytesOfDataUrl(dataUrl);
  return URL.createObjectURL(new Blob([bytes], { type }));
}

export function mayMove(src: string, base: string): boolean {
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
