import { useMemo, type ReactNode } from "react";
import { cn } from "@createrington/ui";
import { openLink } from "@/lib/links";
import { parseMarkdown, type Block, type Inline } from "@/lib/markdown";
import { Hint } from "@/components/ui/hint";

interface MarkdownProps {
  source: string;
  className?: string;
}

function showsItsAddress(link: Extract<Inline, { kind: "link" }>): boolean {
  const [only, ...others] = link.children;
  return others.length === 0 && only?.kind === "text" && only.text === link.url;
}

function inline(nodes: Inline[]): ReactNode {
  return nodes.map((node, index) => {
    if (node.kind === "text") return node.text;
    if (node.kind === "code") {
      return (
        <code key={index} className="bg-muted rounded px-1 py-0.5 text-[0.9em]">
          {node.text}
        </code>
      );
    }
    if (node.kind === "strong") {
      return (
        <strong key={index} className="text-foreground font-semibold">
          {inline(node.children)}
        </strong>
      );
    }
    if (node.kind === "emphasis") {
      return <em key={index}>{inline(node.children)}</em>;
    }
    return (
      <Hint
        key={index}
        text={node.url}
        side="top"
        when={() => !showsItsAddress(node)}
      >
        <button
          type="button"
          className="text-primary cursor-pointer text-left underline-offset-4 hover:underline"
          onClick={() => openLink(node.url).catch(() => undefined)}
        >
          {inline(node.children)}
        </button>
      </Hint>
    );
  });
}

function block(node: Block, index: number): ReactNode {
  if (node.kind === "heading") {
    return (
      <p key={index} className="text-foreground font-semibold">
        {inline(node.children)}
      </p>
    );
  }
  if (node.kind === "list") {
    const List = node.ordered ? "ol" : "ul";
    return (
      <List
        key={index}
        className={cn(
          "flex flex-col gap-1 pl-5",
          node.ordered ? "list-decimal" : "list-disc",
        )}
      >
        {node.items.map((item, position) => (
          <li key={position}>{inline(item)}</li>
        ))}
      </List>
    );
  }
  return (
    <p key={index} className="whitespace-pre-line">
      {inline(node.children)}
    </p>
  );
}

export function Markdown({ source, className }: MarkdownProps) {
  const blocks = useMemo(() => parseMarkdown(source), [source]);

  return (
    <div className={cn("flex flex-col gap-2", className)}>
      {blocks.map(block)}
    </div>
  );
}
