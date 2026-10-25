import { siteNamed, type ContentSite } from "./contents";
import type { ProjectSource } from "./generated/ProjectSource";
import { parseInline } from "./markdown";
import { isWebLink } from "./webLink";

export type RichInline =
  | { kind: "text"; text: string }
  | { kind: "code"; text: string }
  | { kind: "strong"; children: RichInline[] }
  | { kind: "emphasis"; children: RichInline[] }
  | { kind: "link"; url: string; children: RichInline[] }
  | { kind: "image"; url: string; alt: string }
  | { kind: "break" };

export type RichBlock =
  | { kind: "paragraph"; children: RichInline[] }
  | { kind: "heading"; level: number; children: RichInline[] }
  | { kind: "list"; ordered: boolean; items: RichInline[][] }
  | { kind: "code"; text: string }
  | { kind: "quote"; children: RichBlock[] }
  | { kind: "rule" }
  | { kind: "table"; rows: RichInline[][][] };

export type RichFormat = "html" | "markdown";

const PICTURE_HOSTS = ["cdn.modrinth.com", "media.forgecdn.net"];
const SITE_ORIGINS: Record<ContentSite, string> = {
  curseforge: "https://www.curseforge.com",
  modrinth: "https://modrinth.com",
};
const SKIPPED_TAGS = new Set([
  "SCRIPT",
  "STYLE",
  "NOSCRIPT",
  "TEMPLATE",
  "HEAD",
  "SVG",
  "VIDEO",
  "AUDIO",
  "OBJECT",
  "EMBED",
  "FORM",
  "INPUT",
  "BUTTON",
  "SELECT",
  "TEXTAREA",
  "CANVAS",
  "LINK",
  "META",
]);
const BLOCK_TAGS = new Set([
  "P",
  "DIV",
  "SECTION",
  "ARTICLE",
  "CENTER",
  "HEADER",
  "FOOTER",
  "MAIN",
  "ASIDE",
  "NAV",
  "FIGURE",
  "FIGCAPTION",
  "DETAILS",
  "SUMMARY",
  "DL",
  "DT",
  "DD",
  "ADDRESS",
  "LI",
]);
const INLINE_BROKEN_TAGS = new Set([
  "UL",
  "OL",
  "PRE",
  "BLOCKQUOTE",
  "TABLE",
  "TR",
  "HR",
]);
const HEADING = /^H([1-6])$/;
const ENTITIES: Record<string, string> = {
  amp: "&",
  lt: "<",
  gt: ">",
  quot: '"',
  apos: "'",
  nbsp: " ",
};
const LAST_CODE_POINT = 0x10ffff;
const QUOTE_DEPTH = 8;

export function formatOf(site: ProjectSource): RichFormat {
  return site === "curseforge" ? "html" : "markdown";
}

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

function hasContent(nodes: RichInline[]): boolean {
  return nodes.some((node) => {
    switch (node.kind) {
      case "text":
      case "code":
        return node.text.trim() !== "";
      case "image":
        return true;
      case "break":
        return false;
      default:
        return hasContent(node.children);
    }
  });
}

function trimmed(nodes: RichInline[]): RichInline[] {
  const result = nodes.filter(
    (node, index) =>
      !(node.kind === "break" && nodes[index - 1]?.kind === "break"),
  );
  while (result.length > 0) {
    const first = result[0];
    if (first.kind === "break") {
      result.shift();
    } else if (first.kind === "text") {
      const text = first.text.replace(/^\s+/, "");
      if (text) {
        result[0] = { kind: "text", text };
        break;
      }
      result.shift();
    } else {
      break;
    }
  }
  while (result.length > 0) {
    const last = result[result.length - 1];
    if (last.kind === "break") {
      result.pop();
    } else if (last.kind === "text") {
      const text = last.text.replace(/\s+$/, "");
      if (text) {
        result[result.length - 1] = { kind: "text", text };
        break;
      }
      result.pop();
    } else {
      break;
    }
  }
  return result;
}

class Blocks {
  readonly blocks: RichBlock[] = [];
  private run: RichInline[] = [];

  inline(node: RichInline) {
    this.run.push(node);
  }

  flush() {
    const children = trimmed(this.run);
    this.run = [];
    if (hasContent(children)) this.blocks.push({ kind: "paragraph", children });
  }

  block(block: RichBlock) {
    this.flush();
    this.blocks.push(block);
  }
}

function inlineOf(node: Node, site: ProjectSource): RichInline[] {
  const nodes: RichInline[] = [];
  const push = (child: RichInline) => nodes.push(child);
  for (const child of node.childNodes) convertNode(child, site, null, push);
  return nodes;
}

function convertNode(
  node: Node,
  site: ProjectSource,
  blocks: Blocks | null,
  inline: (node: RichInline) => void,
) {
  if (node.nodeType === Node.TEXT_NODE) {
    const text = (node.textContent ?? "").replace(/\s+/g, " ");
    if (text) inline({ kind: "text", text });
    return;
  }
  if (node.nodeType !== Node.ELEMENT_NODE) return;
  const element = node as Element;
  const tag = element.tagName.toUpperCase();
  if (SKIPPED_TAGS.has(tag)) return;
  const children = () => {
    for (const child of element.childNodes) {
      convertNode(child, site, blocks, inline);
    }
  };
  const heading = HEADING.exec(tag);
  if (
    !blocks &&
    (heading || BLOCK_TAGS.has(tag) || INLINE_BROKEN_TAGS.has(tag))
  ) {
    inline({ kind: "break" });
    children();
    inline({ kind: "break" });
    return;
  }
  if (blocks && heading) {
    blocks.block({
      kind: "heading",
      level: Number(heading[1]),
      children: trimmed(inlineOf(element, site)),
    });
    return;
  }
  if (blocks && (tag === "UL" || tag === "OL")) {
    const items: RichInline[][] = [];
    for (const item of element.children) {
      if (item.tagName.toUpperCase() !== "LI") continue;
      const content = trimmed(inlineOf(item, site));
      if (hasContent(content)) items.push(content);
    }
    if (items.length > 0) {
      blocks.block({ kind: "list", ordered: tag === "OL", items });
    }
    return;
  }
  if (blocks && tag === "PRE") {
    const text = (element.textContent ?? "").replace(/^\n+|\s+$/g, "");
    if (text) blocks.block({ kind: "code", text });
    return;
  }
  if (blocks && tag === "BLOCKQUOTE") {
    const inner = new Blocks();
    for (const child of element.childNodes) {
      convertNode(child, site, inner, (node) => inner.inline(node));
    }
    inner.flush();
    if (inner.blocks.length > 0) {
      blocks.block({ kind: "quote", children: inner.blocks });
    }
    return;
  }
  if (blocks && tag === "HR") {
    blocks.block({ kind: "rule" });
    return;
  }
  if (blocks && tag === "TABLE") {
    const rows: RichInline[][][] = [];
    for (const row of element.querySelectorAll("tr")) {
      const cells: RichInline[][] = [];
      for (const cell of row.children) {
        const name = cell.tagName.toUpperCase();
        if (name === "TD" || name === "TH") {
          cells.push(trimmed(inlineOf(cell, site)));
        }
      }
      if (cells.length > 0) rows.push(cells);
    }
    if (rows.length > 0) blocks.block({ kind: "table", rows });
    return;
  }
  if (blocks && tag === "IFRAME") {
    const url = linkUrl(element.getAttribute("src"), site);
    if (!url) return;
    blocks.block({
      kind: "paragraph",
      children: [
        {
          kind: "link",
          url,
          children: [{ kind: "text", text: `Embedded page on ${hostOf(url)}` }],
        },
      ],
    });
    return;
  }
  if (blocks && BLOCK_TAGS.has(tag)) {
    blocks.flush();
    children();
    blocks.flush();
    return;
  }
  switch (tag) {
    case "BR":
      inline({ kind: "break" });
      return;
    case "IMG": {
      const url = pictureUrl(element.getAttribute("src"));
      if (url) {
        inline({ kind: "image", url, alt: element.getAttribute("alt") ?? "" });
      }
      return;
    }
    case "A": {
      const url = linkUrl(element.getAttribute("href"), site);
      const content = trimmed(inlineOf(element, site));
      if (url && hasContent(content)) {
        inline({ kind: "link", url, children: content });
      } else {
        content.forEach(inline);
      }
      return;
    }
    case "STRONG":
    case "B":
      inline({ kind: "strong", children: inlineOf(element, site) });
      return;
    case "EM":
    case "I":
      inline({ kind: "emphasis", children: inlineOf(element, site) });
      return;
    case "CODE":
    case "KBD":
    case "SAMP": {
      const text = element.textContent ?? "";
      if (text) inline({ kind: "code", text });
      return;
    }
    default:
      children();
  }
}

function hostOf(url: string): string {
  return url.slice("https://".length).split(/[/?#]/)[0];
}

export function parseHtml(html: string, site: ProjectSource): RichBlock[] {
  const document = new DOMParser().parseFromString(html, "text/html");
  const blocks = new Blocks();
  for (const child of document.body.childNodes) {
    convertNode(child, site, blocks, (node) => blocks.inline(node));
  }
  blocks.flush();
  return blocks.blocks;
}

function character(code: number, whole: string): string {
  return code <= LAST_CODE_POINT ? String.fromCodePoint(code) : whole;
}

function decodeEntities(text: string): string {
  return text.replace(/&(#x[0-9a-f]+|#\d+|[a-z]+);/gi, (whole, entity) => {
    const name = String(entity).toLowerCase();
    if (name.startsWith("#x")) {
      return character(parseInt(name.slice(2), 16), whole);
    }
    if (name.startsWith("#")) return character(Number(name.slice(1)), whole);
    return ENTITIES[name] ?? whole;
  });
}

function attribute(tag: string, name: string): string | null {
  const match = new RegExp(
    `\\s${name}\\s*=\\s*("([^"]*)"|'([^']*)'|([^\\s>]+))`,
    "i",
  ).exec(tag);
  if (!match) return null;
  return match[2] ?? match[3] ?? match[4] ?? null;
}

function withoutHtml(source: string): string {
  return source
    .replace(/<!--[\s\S]*?-->/g, "")
    .replace(/<(script|style)\b[^>]*>[\s\S]*?<\/\1>/gi, "")
    .replace(/<img\b[^>]*>/gi, (tag) => {
      const src = attribute(tag, "src");
      return src ? `![${attribute(tag, "alt") ?? ""}](${src})` : "";
    })
    .replace(/<a\b[^>]*>([\s\S]*?)<\/a>/gi, (tag, inner: string) => {
      const href = attribute(tag, "href");
      const label = inner
        .replace(/\n\s*(?:>\s?)+/g, " ")
        .replace(/\s+/g, " ")
        .trim();
      return href && label ? `[${label}](${href})` : inner;
    })
    .replace(/<h([1-6])\b[^>]*>([\s\S]*?)<\/h\1>/gi, (_, level, inner) => {
      return `\n\n${"#".repeat(Number(level))} ${String(inner).trim()}\n\n`;
    })
    .replace(/<br\s*\/?>/gi, "\n")
    .replace(
      /<\/?(p|div|details|summary|center|li|ul|ol|blockquote|tr|table|section|figure|figcaption|hr)\b[^>]*>/gi,
      "\n\n",
    )
    .replace(/<(?!(?:https?:\/\/|mailto:)[^\s<>]+>)\/?[a-z][^>]*>/gi, "");
}

const CODE_SPANS = /(```[\s\S]*?(?:```|$)|~~~[\s\S]*?(?:~~~|$)|`[^`\n]+`)/g;

function withoutHtmlOutsideCode(source: string): string {
  return source
    .split(CODE_SPANS)
    .map((part, index) =>
      index % 2 === 1 ? part : decodeEntities(withoutHtml(part)),
    )
    .join("");
}

const TOKEN =
  /(`[^`\n]+`)|!\[([^\]]*)\]\(([^)\s]+)(?:\s+"[^"]*")?\)|<((?:https?:\/\/|mailto:)[^\s<>]+)>/g;
const LINKED_IMAGE = /\[(!\[[^\]]*\]\([^)]*\))\]\([^)]*\)/g;
const OTHER_LINK =
  /(!?)\[([^\]]*)\]\((?!https:\/\/)(?:(?:[^()]|\([^()]*\))*|[^)]*)\)/g;
const FENCE = /^\s*(```|~~~)/;
const MARK_HEADING = /^(#{1,6})\s+(.+)$/;
const RULE = /^\s*([-*_])(\s*\1){2,}\s*$/;
const QUOTE = /^\s*>\s?(.*)$/;
const BULLET = /^\s*[-*+]\s+(.+)$/;
const NUMBERED = /^\s*\d+[.)]\s+(.+)$/;
const TABLE_ROW = /^\s*\|.*\|\s*$/;
const TABLE_RULE = /^\s*\|?\s*:?-+:?\s*(\|\s*:?-+:?\s*)*\|?\s*$/;

function markdownInline(source: string): RichInline[] {
  const text = source
    .replace(LINKED_IMAGE, "$1")
    .replace(OTHER_LINK, (_, picture: string, label: string) =>
      picture ? "" : label,
    );
  const nodes: RichInline[] = [];
  let read = 0;
  for (const match of text.matchAll(TOKEN)) {
    const [whole, codeSpan, alt, picture, address] = match;
    if (codeSpan !== undefined) continue;
    if (match.index > read) {
      nodes.push(...parseInline(text.slice(read, match.index)));
    }
    if (address === undefined) {
      const url = pictureUrl(picture);
      if (url) nodes.push({ kind: "image", url, alt });
    } else if (isWebLink(address)) {
      nodes.push({
        kind: "link",
        url: address,
        children: [{ kind: "text", text: address }],
      });
    } else {
      nodes.push({ kind: "text", text: address });
    }
    read = match.index + whole.length;
  }
  if (read < text.length) nodes.push(...parseInline(text.slice(read)));
  return nodes;
}

function tableCells(line: string): RichInline[][] {
  const inner = line.trim().replace(/^\||\|$/g, "");
  return inner.split("|").map((cell) => trimmed(markdownInline(cell.trim())));
}

function markdownBlocks(lines: string[], depth: number): RichBlock[] {
  const blocks: RichBlock[] = [];
  let paragraph: string[] = [];
  let list: { ordered: boolean; items: RichInline[][] } | null = null;
  let quote: string[] = [];

  const endParagraph = () => {
    if (paragraph.length === 0) return;
    const children = trimmed(markdownInline(paragraph.join("\n")));
    if (hasContent(children)) blocks.push({ kind: "paragraph", children });
    paragraph = [];
  };
  const endList = () => {
    if (list && list.items.length > 0) blocks.push({ kind: "list", ...list });
    list = null;
  };
  const endQuote = () => {
    if (quote.length === 0) return;
    const children = markdownBlocks(quote, depth + 1);
    if (children.length > 0) blocks.push({ kind: "quote", children });
    quote = [];
  };
  const endAll = () => {
    endParagraph();
    endList();
    endQuote();
  };

  for (let index = 0; index < lines.length; index += 1) {
    const line = lines[index];
    const fence = FENCE.exec(line);
    if (fence) {
      endAll();
      const code: string[] = [];
      index += 1;
      while (
        index < lines.length &&
        !lines[index].trim().startsWith(fence[1])
      ) {
        code.push(lines[index]);
        index += 1;
      }
      const text = code.join("\n").trim();
      if (text) blocks.push({ kind: "code", text });
      continue;
    }
    const quoted = depth < QUOTE_DEPTH ? QUOTE.exec(line) : null;
    if (quoted) {
      endParagraph();
      endList();
      quote.push(quoted[1]);
      continue;
    }
    endQuote();
    if (
      TABLE_ROW.test(line) &&
      index + 1 < lines.length &&
      TABLE_RULE.test(lines[index + 1])
    ) {
      endAll();
      const rows: RichInline[][][] = [tableCells(line)];
      index += 2;
      while (index < lines.length && TABLE_ROW.test(lines[index])) {
        rows.push(tableCells(lines[index]));
        index += 1;
      }
      index -= 1;
      blocks.push({ kind: "table", rows });
      continue;
    }
    const bullet = BULLET.exec(line);
    const numbered = bullet ? null : NUMBERED.exec(line);
    const item = bullet ?? numbered;
    if (item) {
      endParagraph();
      const ordered = numbered !== null;
      if (list && list.ordered !== ordered) endList();
      list ??= { ordered, items: [] };
      const children = trimmed(markdownInline(item[1].trim()));
      if (hasContent(children)) list.items.push(children);
      continue;
    }
    const trimmedLine = line.trim();
    if (trimmedLine === "") {
      endParagraph();
      continue;
    }
    endList();
    if (RULE.test(line)) {
      endParagraph();
      blocks.push({ kind: "rule" });
      continue;
    }
    const heading = MARK_HEADING.exec(trimmedLine);
    if (heading) {
      endParagraph();
      blocks.push({
        kind: "heading",
        level: heading[1].length,
        children: trimmed(markdownInline(heading[2].replace(/\s+#+$/, ""))),
      });
      continue;
    }
    paragraph.push(trimmedLine);
  }
  endAll();
  return blocks;
}

export function parseMarkdownRich(source: string): RichBlock[] {
  const lines = withoutHtmlOutsideCode(source)
    .replace(/\r\n?/g, "\n")
    .split("\n");
  return markdownBlocks(lines, 0);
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
