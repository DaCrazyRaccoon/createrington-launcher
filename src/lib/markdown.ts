import { isWebLink } from "./webLink";

export type Inline =
  | { kind: "text"; text: string }
  | { kind: "code"; text: string }
  | { kind: "strong"; children: Inline[] }
  | { kind: "emphasis"; children: Inline[] }
  | { kind: "link"; url: string; children: Inline[] };

export type Block =
  | { kind: "paragraph"; children: Inline[] }
  | { kind: "heading"; children: Inline[] }
  | { kind: "list"; ordered: boolean; items: Inline[][] };

const INLINE =
  /`([^`\n]+)`|\[([^\]\n]+)\]\((https:\/\/[^\s)]+)\)|\*\*(?=\S)([\s\S]+?)(?<=\S)\*\*|\*(?=\S)([^*\n]+?)(?<=\S)\*|(?<![A-Za-z0-9])_(?=\S)([^_\n]+?)(?<=\S)_(?![A-Za-z0-9])|(https:\/\/[^\s<>()]*[^\s<>().,;:!?])/g;
const HEADING = /^#{1,6}\s+(.+)$/;
const BULLET = /^\s*[-*+]\s+(.+)$/;
const NUMBERED = /^\s*\d+[.)]\s+(.+)$/;

export function parseInline(text: string): Inline[] {
  const nodes: Inline[] = [];
  let read = 0;
  for (const match of text.matchAll(INLINE)) {
    const [whole, code, linkText, linkUrl, strong, starred, underscored, bare] =
      match;
    if (match.index > read) {
      nodes.push({ kind: "text", text: text.slice(read, match.index) });
    }
    const address = linkUrl ?? bare;
    if (address !== undefined && !isWebLink(address)) {
      nodes.push({ kind: "text", text: whole });
    } else if (code !== undefined) {
      nodes.push({ kind: "code", text: code });
    } else if (linkUrl !== undefined) {
      nodes.push({
        kind: "link",
        url: linkUrl,
        children: parseInline(linkText),
      });
    } else if (strong !== undefined) {
      nodes.push({ kind: "strong", children: parseInline(strong) });
    } else if (bare !== undefined) {
      nodes.push({
        kind: "link",
        url: bare,
        children: [{ kind: "text", text: bare }],
      });
    } else {
      nodes.push({
        kind: "emphasis",
        children: parseInline(starred ?? underscored),
      });
    }
    read = match.index + whole.length;
  }
  if (read < text.length) nodes.push({ kind: "text", text: text.slice(read) });
  return nodes;
}

export function parseMarkdown(source: string): Block[] {
  const blocks: Block[] = [];
  let paragraph: string[] = [];
  let list: { ordered: boolean; items: Inline[][] } | null = null;

  const endParagraph = () => {
    if (paragraph.length === 0) return;
    blocks.push({
      kind: "paragraph",
      children: parseInline(paragraph.join("\n")),
    });
    paragraph = [];
  };
  const endList = () => {
    if (list) blocks.push({ kind: "list", ...list });
    list = null;
  };

  for (const line of source.replace(/\r\n?/g, "\n").split("\n")) {
    const bullet = BULLET.exec(line);
    const numbered = bullet ? null : NUMBERED.exec(line);
    const item = bullet ?? numbered;
    if (item) {
      endParagraph();
      const ordered = numbered !== null;
      if (list && list.ordered !== ordered) endList();
      list ??= { ordered, items: [] };
      list.items.push(parseInline(item[1].trim()));
      continue;
    }
    endList();
    const heading = HEADING.exec(line.trim());
    if (heading) {
      endParagraph();
      blocks.push({ kind: "heading", children: parseInline(heading[1]) });
    } else if (line.trim() === "") {
      endParagraph();
    } else {
      paragraph.push(line.trim());
    }
  }
  endParagraph();
  endList();
  return blocks;
}
