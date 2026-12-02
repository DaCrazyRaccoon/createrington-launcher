import { siteNamed, type ContentSite } from "../contents";
import type { ProjectSource } from "../generated/ProjectSource";
import { isWebLink } from "../web-link";

// The window's CSP (img-src in tauri.conf.json) blocks a picture of a host it does not name.
const PICTURE_HOSTS = ["cdn.modrinth.com", "media.forgecdn.net"];
const SITE_ORIGINS: Record<ContentSite, string> = {
  curseforge: "https://www.curseforge.com",
  modrinth: "https://modrinth.com",
};

export function pictureUrl(raw: string | null | undefined): string | null {
  if (!raw) return null;
  const url = raw.trim();
  if (!isWebLink(url)) return null;
  const host = url.slice("https://".length).split(/[/?#]/)[0];
  return PICTURE_HOSTS.includes(host) ? url : null;
}

export function linkUrl(
  raw: string | null | undefined,
  site: ProjectSource,
): string | null {
  if (!raw) return null;
  let url = raw.trim();
  const origin = siteNamed(site);
  if (url.startsWith("//")) {
    url = `https:${url}`;
  } else if (url.startsWith("/") && origin) {
    url = `${SITE_ORIGINS[origin]}${url}`;
  }
  const linkout = `${SITE_ORIGINS.curseforge}/linkout?`;
  if (url.startsWith(linkout)) {
    const remote = new URLSearchParams(url.slice(linkout.length)).get(
      "remoteUrl",
    );
    if (!remote) return null;
    url = remote.trim();
    if (!isWebLink(url)) {
      try {
        url = decodeURIComponent(url);
      } catch {
        return null;
      }
    }
  }
  return isWebLink(url) ? url : null;
}
