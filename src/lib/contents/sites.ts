import type { ContentSite } from "../generated/ContentSite";
import type { ProjectSource } from "../generated/ProjectSource";

export function siteNamed(source: ProjectSource): ContentSite | null {
  return source === "curseforge" || source === "modrinth" ? source : null;
}

export const SITE_LABELS: Record<ContentSite, string> = {
  curseforge: "CurseForge",
  modrinth: "Modrinth",
};

export function siteLabel(source: ProjectSource): string {
  const site = siteNamed(source);
  return site ? SITE_LABELS[site] : source;
}
