import type { ProjectSource } from "../generated/ProjectSource";
import { parseHtml } from "./html";
import { parseMarkdownRich } from "./markdown";
import type { RichBlock } from "./nodes";

export type { RichBlock, RichInline } from "./nodes";
export { linkUrl, pictureUrl } from "./urls";

export type RichFormat = "html" | "markdown";

export function formatOf(site: ProjectSource): RichFormat {
  return site === "curseforge" ? "html" : "markdown";
}

export function parseRichText(
  source: string,
  format: RichFormat,
  site: ProjectSource,
): RichBlock[] {
  return format === "html"
    ? parseHtml(source, site)
    : parseMarkdownRich(source);
}
