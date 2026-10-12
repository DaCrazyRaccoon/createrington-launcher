import type { CSSProperties } from "react";
import { cn } from "@createrington/ui";
import { type StyledText } from "../lib/servers";

const OBFUSCATED_BLOCK = "▒";

function styleOf(run: StyledText): CSSProperties {
  const decorations = [
    run.underlined ? "underline" : null,
    run.strikethrough ? "line-through" : null,
  ].filter((decoration) => decoration !== null);
  return {
    color: run.color,
    fontWeight: run.bold ? 700 : undefined,
    fontStyle: run.italic ? "italic" : undefined,
    textDecorationLine:
      decorations.length > 0 ? decorations.join(" ") : undefined,
  };
}

function textOf(run: StyledText): string {
  return run.obfuscated
    ? OBFUSCATED_BLOCK.repeat([...run.text].length)
    : run.text;
}

interface MotdProps {
  lines: StyledText[][];
  rows: number;
  className?: string;
}

export function Motd({ lines, rows, className }: MotdProps) {
  return (
    <div className={cn("flex flex-col", className)}>
      {Array.from({ length: rows }, (_, index) => (
        <div key={index} className="truncate">
          {(lines[index] ?? []).map((run, position) => (
            <span key={position} style={styleOf(run)}>
              {textOf(run)}
            </span>
          ))}
        </div>
      ))}
    </div>
  );
}
