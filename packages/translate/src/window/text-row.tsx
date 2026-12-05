import { Fragment, useEffect, useRef } from "react";
import { Button, cn } from "@createrington/ui";
import { EyeOff, Info, Volume2 } from "lucide-react";
import { formsOf, isCounted, shortOf, type Entry } from "../catalogue";
import { canBeTyped, statusOf, typedOf, type Work } from "../work";
import { Editor } from "./editor";
import { Dot, Pill } from "./parts";
import type { Row } from "./screen";

interface TextRowProps {
  row: Row;
  entry: Entry;
  work: Work;
  language: string;
  open: boolean;
  onOpen: () => void;
  onType: (text: string) => void;
  onNext: () => void;
}

const TOKEN = /(\{\w+\}|<\/?\d+\/?>|#)/;

function Marked({ text }: { text: string }) {
  return (
    <>
      {text.split(TOKEN).map((piece, at) =>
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

function ClosedRow({ row, entry, work, onOpen }: TextRowProps) {
  const status = statusOf(entry, work);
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
          {typedOf(entry, work) || "Not translated"}
        </span>
      </span>
      <Pills row={row} entry={entry} />
    </button>
  );
}

function OpenRow({ row, entry, work, language, onType, onNext }: TextRowProps) {
  const whole = useRef<HTMLDivElement>(null);
  const text = typedOf(entry, work);
  const typed = canBeTyped(entry);
  const [file, ...others] = entry.files;

  useEffect(() => {
    whole.current?.scrollIntoView?.({ block: "nearest" });
  }, []);

  return (
    <div
      ref={whole}
      role="group"
      aria-label={shortOf(entry.english)}
      className="border-primary/35 bg-card mx-2 my-1.5 flex flex-col gap-2.5 rounded-xl border p-3.5"
    >
      <div className="flex items-start gap-2.5">
        <Dot status={statusOf(entry, work)} />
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
      {typed ? (
        <Editor
          entry={entry}
          text={text}
          language={language}
          values={row.gone ? undefined : row.values[0]}
          onType={onType}
          onNext={onNext}
        />
      ) : (
        <>
          <p
            className={cn(
              "border-input bg-input/30 min-h-9 rounded-md border px-2.5 py-1.5 break-words select-text",
              text === "" && "text-muted-foreground",
            )}
          >
            {text || "Not translated"}
          </p>
          <p className="text-muted-foreground text-[13px]">
            A counted text cannot be written here yet.
          </p>
        </>
      )}
      {row.gone && (
        <p className="text-muted-foreground flex items-center gap-1.5 text-[13px]">
          <EyeOff className="size-4 shrink-0" />
          Not on the launcher&apos;s screen right now
        </p>
      )}
      <div className="flex items-center gap-2">
        <p className="text-muted-foreground min-w-0 flex-1 truncate font-mono text-[11px]">
          {file}
          {others.length > 0 && ` and ${others.length} more`}
        </p>
        {typed && (
          <Button
            variant="ghost"
            size="sm"
            disabled={text === entry.english}
            onClick={() => onType(entry.english)}
          >
            Same as English
          </Button>
        )}
        <Button size="sm" onClick={onNext}>
          Next
          <kbd className="bg-primary-foreground/15 rounded px-1 font-mono text-[10px]">
            Enter
          </kbd>
        </Button>
      </div>
    </div>
  );
}

export function TextRow(props: TextRowProps) {
  return props.open ? <OpenRow {...props} /> : <ClosedRow {...props} />;
}
