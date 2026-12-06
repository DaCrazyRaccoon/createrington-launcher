import { Fragment, type ReactNode } from "react";
import { cn } from "@createrington/ui";
import { TriangleAlert } from "lucide-react";
import type { CountedFault } from "../counted";
import { problemOf } from "../wording";
import type { Status } from "../work";

const DOTS: Record<Status, string> = {
  none: "border-muted-foreground",
  done: "border-success bg-success",
  yours: "border-primary bg-primary",
  problem: "border-destructive bg-destructive",
};
const HEARD: Partial<Record<Status, string>> = {
  yours: "Changed here",
  problem: "Has a problem",
};

export function Dot({ status }: { status: Status }) {
  return (
    <span
      className={cn(
        "mt-1.5 size-2 shrink-0 rounded-full border-[1.5px]",
        DOTS[status],
      )}
    >
      {HEARD[status] && <span className="sr-only">{HEARD[status]}</span>}
    </span>
  );
}

export function Pill({ children }: { children: ReactNode }) {
  return (
    <span className="border-border bg-secondary text-muted-foreground inline-flex h-5 shrink-0 items-center gap-1.5 rounded-full border px-2 text-[11px] leading-none font-medium whitespace-nowrap [&_svg]:size-3">
      {children}
    </span>
  );
}

export function Caption({ children }: { children: ReactNode }) {
  return (
    <span className="text-muted-foreground text-[11px] font-semibold tracking-wider uppercase">
      {children}
    </span>
  );
}

export function Count({ children }: { children: ReactNode }) {
  return (
    <span className="text-muted-foreground font-normal tabular-nums">
      {children}
    </span>
  );
}

export function Val({ children }: { children: ReactNode }) {
  return (
    <span className="bg-secondary text-primary rounded px-1 font-mono text-xs">
      {children}
    </span>
  );
}

const MARK = /(<\/?\d+\/?>)/;

function piecesOf(text: string): { text: string; marked: boolean }[] {
  const pieces = [];
  let depth = 0;
  for (const [at, piece] of text.split(MARK).entries()) {
    if (at % 2 === 0) pieces.push({ text: piece, marked: depth > 0 });
    else if (piece.startsWith("</")) depth -= 1;
    else if (!piece.endsWith("/>")) depth += 1;
  }
  return pieces;
}

/** A text as the launcher draws it, with the words inside the marks of an element in bold. */
export function Made({ text }: { text: string }) {
  return (
    <>
      {piecesOf(text).map((piece, at) =>
        piece.marked ? (
          <b key={at} className="font-bold">
            {piece.text}
          </b>
        ) : (
          <Fragment key={at}>{piece.text}</Fragment>
        ),
      )}
    </>
  );
}

export function Faults({
  faults,
  language,
}: {
  faults: readonly CountedFault[];
  language: string;
}) {
  if (faults.length === 0) return null;
  return (
    <div
      role="status"
      className="border-destructive/35 bg-destructive/8 flex items-start gap-2.5 rounded-lg border px-3 py-2 text-[13px]"
    >
      <TriangleAlert className="text-destructive mt-0.5 size-4 shrink-0" />
      <div className="flex flex-col gap-1">
        {faults.map((fault) => {
          const problem = problemOf(fault, language);
          return <p key={problem}>{problem}</p>;
        })}
        <p className="text-muted-foreground">
          Kept here, and left out of the saved file until it is right.
        </p>
      </div>
    </div>
  );
}
