const WEB_SCHEME = "https://";
const HOST = /^[A-Za-z0-9.:-]+$/;
const VISIBLE_ASCII = /^[!-~]+$/;
const QUOTING = /["'<>\\`]/;

export function isWebLink(address: string): boolean {
  if (!address.startsWith(WEB_SCHEME)) return false;
  const rest = address.slice(WEB_SCHEME.length);
  const host = rest.split(/[/?#]/)[0];
  return HOST.test(host) && VISIBLE_ASCII.test(rest) && !QUOTING.test(rest);
}

export function linkLabel(address: string): string {
  return address.startsWith(WEB_SCHEME)
    ? address.slice(WEB_SCHEME.length)
    : address;
}
