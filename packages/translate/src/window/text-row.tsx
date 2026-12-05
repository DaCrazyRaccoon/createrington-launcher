import { Fragment } from "react";
import { cn } from "@createrington/ui";
import { Info, Volume2 } from "lucide-react";
import { formsOf, isCounted, shortOf, type Entry } from "../catalogue";
import { Dot, Pill, type Status } from "./parts";
import type { Row } from "./screen";

interface TextRowProps {
  row: Row;
  entry: Entry;
  open: boolean;
  onOpen: () => void;
}

const VALUE = /(\{\w+\}|#)/;

function Marked({ text }: { text: string }) {
  return (
    <>
      {text.split(VALUE).map((piece, at) =>
        at % 2 === 1 ? (
          <span
            key={at}
            className="bg-secondary text-primary rounded px-1 font-mono text-xs"
          >
            {piece}
          </span>
        ) : (
          <Fragment key={at}>{piece}</Fragment>
        ),
      )}
    </>
  );
}

function Pills({ row, entry }: { row: Row; entry: Entry }) {
  return (
    <>
      {row.kind === "spoken" && (
        <Pill>
          <Volume2 />
          Read aloud
        </Pill>
      )}
      {isCounted(entry.english) && <Pill>Counted</Pill>}
    </>
  );
}

export function TextRow({ row, entry, open, onOpen }: TextRowProps) {
  const status: Status = entry.translation === "" ? "none" : "done";
  if (!open) {
    return (
      <button
        type="button"
        className={cn(
          "hover:bg-hover focus-visible:bg-hover border-edge flex w-full items-start gap-2.5 border-b px-4 py-2 text-left outline-none",
          row.gone && "opacity-60",
        )}
        onClick={onOpen}
      >
        <Dot status={status} />
        <span className="min-w-0 flex-1">
          <span className="block truncate font-medium">
            {shortOf(entry.english)}
          </span>
          <span
            className={cn(
              "text-muted-foreground block truncate text-[13px]",
              status === "none" && "opacity-55",
            )}
          >
            {entry.translation || "Not translated"}
          </span>
        </span>
        <Pills row={row} entry={entry} />
      </button>
    );
  }
  const [file, ...others] = entry.files;
  return (
    <div
      role="group"
      aria-label={shortOf(entry.english)}
      className="border-primary/35 bg-card mx-2 my-1.5 flex flex-col gap-2.5 rounded-xl border p-3.5"
    >
      <div className="flex items-start gap-2.5">
        <Dot status={status} />
        <p className="min-w-0 flex-1 text-[15px] font-semibold select-text">
          {formsOf(entry.english).map((form) => (
            <span key={form} className="block">
              <Marked text={form} />
            </span>
          ))}
        </p>
        <Pills row={row} entry={entry} />
      </div>
      {entry.notes.map((note) => (
        <p
          key={note}
          className="border-border bg-muted/40 flex items-start gap-2.5 rounded-lg border px-3 py-2 text-[13px]"
        >
          <Info className="text-muted-foreground mt-0.5 size-4 shrink-0" />
          {note}
        </p>
      ))}
      <p
        className={cn(
          "border-input bg-input/30 min-h-9 rounded-md border px-2.5 py-1.5 break-words select-text",
          status === "none" && "text-muted-foreground",
        )}
      >
        {entry.translation || "Not translated"}
      </p>
      {row.gone && (
        <p className="text-muted-foreground text-[13px]">
          Not on the launcher&apos;s screen right now
        </p>
      )}
      {file && (
        <p className="text-muted-foreground truncate font-mono text-[11px]">
          {file}
          {others.length > 0 && ` and ${others.length} more`}
        </p>
      )}
    </div>
  );
}
