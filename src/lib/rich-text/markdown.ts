import { isWebLink } from "../web-link";
import { hasContent, trimmed, type RichBlock, type RichInline } from "./nodes";
import { pictureUrl } from "./urls";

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

function withoutComments(source: string): string {
  let result = "";
  let read = 0;
  for (;;) {
    const start = source.indexOf("<!--", read);
    const end = start === -1 ? -1 : source.indexOf("-->", start + 4);
    if (end === -1) return result + source.slice(read);
    result += source.slice(read, start);
    read = end + 3;
  }
}

function replacePairs(
  source: string,
  opening: RegExp,
  replace: (tag: string, inner: string, name: string) => string,
): string {
  const unclosed = new Set<string>();
  let result = "";
  let read = 0;
  let tagEnd = -1;
  opening.lastIndex = 0;
  for (let found = opening.exec(source); found; found = opening.exec(source)) {
    const name = found[1].toLowerCase();
    if (unclosed.has(name)) continue;
    if (tagEnd < found.index) tagEnd = source.indexOf(">", found.index);
    if (tagEnd === -1) break;
    const closing = new RegExp(`</${name}>`, "gi");
    closing.lastIndex = tagEnd + 1;
    const closed = closing.exec(source);
    if (!closed) {
      unclosed.add(name);
      continue;
    }
    result +=
      source.slice(read, found.index) +
      replace(
        source.slice(found.index, tagEnd + 1),
        source.slice(tagEnd + 1, closed.index),
        name,
      );
    read = closing.lastIndex;
    opening.lastIndex = read;
  }
  return result + source.slice(read);
}

function replaceUpToLast(
  end: string,
  source: string,
  pattern: RegExp,
  replace: (whole: string, ...groups: string[]) => string,
): string {
  const cut = source.lastIndexOf(end) + 1;
  return source.slice(0, cut).replace(pattern, replace) + source.slice(cut);
}

function pictureOfTag(tag: string): string {
  const src = attribute(tag, "src");
  return src ? `![${attribute(tag, "alt") ?? ""}](${src})` : "";
}

function linkOfTag(tag: string, inner: string): string {
  const href = attribute(tag, "href");
  const label = inner
    .replace(/\n[^\S\n]*(?:>[^\S\n]?)+/g, " ")
    .replace(/\s+/g, " ")
    .trim();
  return href && label ? `[${label}](${href})` : inner;
}

function headingOfTag(_: string, inner: string, name: string): string {
  return `\n\n${"#".repeat(Number(name.slice(1)))} ${inner.trim()}\n\n`;
}

const BLOCK_TAG =
  /<\/?(p|div|details|summary|center|li|ul|ol|blockquote|tr|table|section|figure|figcaption|hr)\b[^>]*>/gi;
const OTHER_TAG = /<(?!(?:https?:\/\/|mailto:)[^\s<>]+>)\/?[a-z][^>]*>/gi;

function withoutHtml(source: string): string {
  let text = withoutComments(source);
  text = replacePairs(text, /<(script|style)\b/gi, () => "");
  text = replaceUpToLast(">", text, /<img\b[^>]*>/gi, pictureOfTag);
  text = replacePairs(text, /<(a)\b/gi, linkOfTag);
  text = replacePairs(text, /<(h[1-6])\b/gi, headingOfTag);
  text = text.replace(/<br\s*\/?>/gi, "\n");
  text = replaceUpToLast(">", text, BLOCK_TAG, () => "\n\n");
  return replaceUpToLast(">", text, OTHER_TAG, () => "");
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
  /(`[^`\n]+`)|!\[([^[\]]*)\]\(([^)\s[]+)(?:\s+"[^"]*")?\)|<((?:https?:\/\/|mailto:)[^\s<>]+)>/g;
const LINKED_IMAGE = /\[(!\[[^[\]]*\]\([^)[]*\))\]\([^)]*\)/g;
const OTHER_LINK =
  /(!?)\[([^[\]]*)\]\((?!https:\/\/)(?:(?:[^()]|\([^()]*\))*|[^)]*)\)/g;
const FENCE = /^\s*(```|~~~)/;
const MARK_HEADING = /^(#{1,6})\s+(.+)$/;
const RULE = /^\s*([-*_])(\s*\1){2,}\s*$/;
const QUOTE = /^\s*>\s?(.*)$/;
const BULLET = /^\s*[-*+]\s+(.+)$/;
const NUMBERED = /^\s*\d+[.)]\s+(.+)$/;
const TABLE_ROW = /^\s*\|.*\|\s*$/;
const TABLE_RULE = /^\s*(?:\|\s*)?:?-+:?\s*(?:\|\s*:?-+:?\s*)*(?:\|\s*)?$/;

const INLINE =
  /`([^`\n]+)`|\[([^[\]\n]+)\]\((https:\/\/[^\s)]+)\)|\*\*(?=\S)((?:[^*]|\*(?!\*))+?)(?<=\S)\*\*|\*(?=\S)([^*\n]+?)(?<=\S)\*|(?<![A-Za-z0-9])_(?=\S)([^_\n]+?)(?<=\S)_(?![A-Za-z0-9])|(https:\/\/[^\s<>()]*[^\s<>().,;:!?])/g;

function parseInline(text: string): RichInline[] {
  const nodes: RichInline[] = [];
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

function markdownInline(source: string): RichInline[] {
  const unlinked = replaceUpToLast(
    ")",
    source,
    LINKED_IMAGE,
    (_, picture) => picture,
  );
  const text = replaceUpToLast(
    ")",
    unlinked,
    OTHER_LINK,
    (_, picture, label) => (picture ? "" : label),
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

function withoutClosingHashes(text: string): string {
  let end = text.length;
  while (end > 0 && text[end - 1] === "#") end -= 1;
  let start = end;
  while (start > 0 && /\s/.test(text[start - 1])) start -= 1;
  return start < end && end < text.length ? text.slice(0, start) : text;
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
        children: trimmed(markdownInline(withoutClosingHashes(heading[2]))),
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
