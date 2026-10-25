import { useMemo, type ReactNode } from "react";
import { cn } from "@createrington/ui";
import type { ProjectSource } from "@/lib/contents";
import { openLink } from "@/lib/links";
import {
  parseRichText,
  type RichBlock,
  type RichFormat,
  type RichInline,
} from "@/lib/richText";
import { Hint } from "@/components/ui/hint";

interface RichTextProps {
  source: string;
  format: RichFormat;
  site: ProjectSource;
  className?: string;
}

function showsItsAddress(link: Extract<RichInline, { kind: "link" }>): boolean {
  const [only, ...others] = link.children;
  return others.length === 0 && only?.kind === "text" && only.text === link.url;
}

function inline(nodes: RichInline[]): ReactNode {
  return nodes.map((node, index) => {
    switch (node.kind) {
      case "text":
        return node.text;
      case "break":
        return <br key={index} />;
      case "code":
        return (
          <code
            key={index}
            className="bg-muted rounded px-1 py-0.5 text-[0.9em]"
          >
            {node.text}
          </code>
        );
      case "strong":
        return (
          <strong key={index} className="text-foreground font-semibold">
            {inline(node.children)}
          </strong>
        );
      case "emphasis":
        return <em key={index}>{inline(node.children)}</em>;
      case "image":
        return (
          <img
            key={index}
            src={node.url}
            alt={node.alt}
            loading="lazy"
            draggable={false}
            className="my-1 inline-block max-w-full rounded-md"
          />
        );
      case "link":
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
    }
  });
}

function block(node: RichBlock, index: number): ReactNode {
  switch (node.kind) {
    case "heading":
      return (
        <p
          key={index}
          className={cn(
            "text-foreground mt-1 font-semibold",
            node.level <= 2 && "text-[15px]",
          )}
        >
          {inline(node.children)}
        </p>
      );
    case "list": {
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
    case "code":
      return (
        <pre
          key={index}
          className="bg-muted overflow-x-auto rounded-md px-3 py-2 text-xs whitespace-pre"
        >
          {node.text}
        </pre>
      );
    case "quote":
      return (
        <blockquote
          key={index}
          className="border-border text-muted-foreground flex flex-col gap-2 border-l-2 pl-3"
        >
          {node.children.map(block)}
        </blockquote>
      );
    case "rule":
      return <hr key={index} className="border-border" />;
    case "table":
      return (
        <div key={index} className="overflow-x-auto">
          <table className="border-border border-collapse text-xs">
            <tbody>
              {node.rows.map((row, rowIndex) => (
                <tr key={rowIndex}>
                  {row.map((cell, cellIndex) => (
                    <td
                      key={cellIndex}
                      className="border-border border px-2 py-1 align-top"
                    >
                      {inline(cell)}
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      );
    case "paragraph":
      return (
        <p key={index} className="whitespace-pre-line">
          {inline(node.children)}
        </p>
      );
  }
}

export function RichText({ source, format, site, className }: RichTextProps) {
  const blocks = useMemo(
    () => parseRichText(source, format, site),
    [source, format, site],
  );

  return (
    <div className={cn("flex flex-col gap-2.5", className)}>
      {blocks.map(block)}
    </div>
  );
}
