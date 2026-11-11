import type { ProjectSource } from "../generated/ProjectSource";
import { hasContent, trimmed, type RichBlock, type RichInline } from "./nodes";
import { linkUrl, pictureUrl } from "./urls";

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
