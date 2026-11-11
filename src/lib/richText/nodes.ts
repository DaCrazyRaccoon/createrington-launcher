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

export function hasContent(nodes: RichInline[]): boolean {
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

export function trimmed(nodes: RichInline[]): RichInline[] {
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
