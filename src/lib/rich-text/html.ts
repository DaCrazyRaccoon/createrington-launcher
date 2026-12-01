import { t } from "@lingui/core/macro";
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

function textOf(node: Node): string {
  if (node.nodeType !== Node.TEXT_NODE) return "";
  return (node.textContent ?? "").replace(/\s+/g, " ");
}

function elementOf(node: Node): Element | null {
  if (node.nodeType !== Node.ELEMENT_NODE) return null;
  const element = node as Element;
  return SKIPPED_TAGS.has(element.tagName.toUpperCase()) ? null : element;
}

function inlineOf(node: Node, site: ProjectSource): RichInline[] {
  const nodes: RichInline[] = [];
  const push = (child: RichInline) => nodes.push(child);
  for (const child of node.childNodes) convertInline(child, site, push);
  return nodes;
}

function convertPhrase(
  element: Element,
  site: ProjectSource,
  inline: (node: RichInline) => void,
  descend: (child: Node) => void,
) {
  switch (element.tagName.toUpperCase()) {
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
      for (const child of element.childNodes) descend(child);
  }
}

function convertInline(
  node: Node,
  site: ProjectSource,
  inline: (node: RichInline) => void,
) {
  const text = textOf(node);
  if (text) inline({ kind: "text", text });
  const element = elementOf(node);
  if (!element) return;
  const tag = element.tagName.toUpperCase();
  const descend = (child: Node) => convertInline(child, site, inline);
  if (HEADING.test(tag) || BLOCK_TAGS.has(tag) || INLINE_BROKEN_TAGS.has(tag)) {
    inline({ kind: "break" });
    for (const child of element.childNodes) descend(child);
    inline({ kind: "break" });
    return;
  }
  convertPhrase(element, site, inline, descend);
}

function listOf(element: Element, site: ProjectSource): RichBlock | null {
  const items: RichInline[][] = [];
  for (const item of element.children) {
    if (item.tagName.toUpperCase() !== "LI") continue;
    const content = trimmed(inlineOf(item, site));
    if (hasContent(content)) items.push(content);
  }
  if (items.length === 0) return null;
  return {
    kind: "list",
    ordered: element.tagName.toUpperCase() === "OL",
    items,
  };
}

function codeOf(element: Element): RichBlock | null {
  const text = (element.textContent ?? "").replace(/^\n+/, "").trimEnd();
  return text ? { kind: "code", text } : null;
}

function quoteOf(element: Element, site: ProjectSource): RichBlock | null {
  const inner = new Blocks();
  for (const child of element.childNodes) convertBlock(child, site, inner);
  inner.flush();
  return inner.blocks.length > 0
    ? { kind: "quote", children: inner.blocks }
    : null;
}

function tableOf(element: Element, site: ProjectSource): RichBlock | null {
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
  return rows.length > 0 ? { kind: "table", rows } : null;
}

function embedOf(element: Element, site: ProjectSource): RichBlock | null {
  const url = linkUrl(element.getAttribute("src"), site);
  if (!url) return null;
  const host = hostOf(url);
  return {
    kind: "paragraph",
    children: [
      {
        kind: "link",
        url,
        children: [{ kind: "text", text: t`Embedded page on ${host}` }],
      },
    ],
  };
}

function headingOf(element: Element, site: ProjectSource): RichBlock {
  return {
    kind: "heading",
    level: Number(element.tagName.slice(1)),
    children: trimmed(inlineOf(element, site)),
  };
}

type BlockBuilder = (element: Element, site: ProjectSource) => RichBlock | null;

const BLOCK_BUILDERS = new Map<string, BlockBuilder>([
  ["H1", headingOf],
  ["H2", headingOf],
  ["H3", headingOf],
  ["H4", headingOf],
  ["H5", headingOf],
  ["H6", headingOf],
  ["UL", listOf],
  ["OL", listOf],
  ["PRE", codeOf],
  ["BLOCKQUOTE", quoteOf],
  ["HR", () => ({ kind: "rule" })],
  ["TABLE", tableOf],
  ["IFRAME", embedOf],
]);

function convertBlock(node: Node, site: ProjectSource, blocks: Blocks) {
  const text = textOf(node);
  if (text) blocks.inline({ kind: "text", text });
  const element = elementOf(node);
  if (!element) return;
  const tag = element.tagName.toUpperCase();
  const build = BLOCK_BUILDERS.get(tag);
  if (build) {
    const block = build(element, site);
    if (block) blocks.block(block);
    return;
  }
  const descend = (child: Node) => convertBlock(child, site, blocks);
  if (BLOCK_TAGS.has(tag)) {
    blocks.flush();
    for (const child of element.childNodes) descend(child);
    blocks.flush();
    return;
  }
  convertPhrase(element, site, (inline) => blocks.inline(inline), descend);
}

function hostOf(url: string): string {
  return url.slice("https://".length).split(/[/?#]/)[0];
}

export function parseHtml(html: string, site: ProjectSource): RichBlock[] {
  const document = new DOMParser().parseFromString(html, "text/html");
  const blocks = new Blocks();
  for (const child of document.body.childNodes) {
    convertBlock(child, site, blocks);
  }
  blocks.flush();
  return blocks.blocks;
}
