import { Fragment, useEffect, useRef } from "react";
import { Button, cn } from "@createrington/ui";
import { Copy, EyeOff, Info, Volume2 } from "lucide-react";
import { fieldOf } from "../apostrophes";
import { isCounted, type Entry } from "../catalogue";
import { englishLines, isWhole, sampleOf, shapeOf, shortOf } from "../counted";
import { drawnTextOf } from "../probe/record";
import { alikeLine } from "../wording";
import { boxesOf, statusOf, typedOf, type Typed, type Work } from "../work";
import { CountedEditor } from "./counted-editor";
import { Editor } from "./editor";
import { Dot, Pill, Val } from "./parts";
import type { Row } from "./screen";

interface TextRowProps {
  row: Row;
  entry: Entry;
  /** The other texts that read the same in English. */
  alike?: readonly Entry[];
  work: Work;
  language: string;
  open: boolean;
  /** Drawn pale: the row of a toast that has left the screen. */
  faded?: boolean;
  onOpen: () => void;
  onType: (typed: Typed) => void;
  onNext: () => void;
}

function shortEnglish(entry: Entry): string {
  const shape = shapeOf(entry.english);
  return shape ? drawnTextOf(shortOf(shape, shape.english)) : entry.english;
}

function shortTyped({ row, entry, work, language }: TextRowProps): string {
  const shape = shapeOf(entry.english);
  const model = boxesOf(entry, work);
  if (!shape || !model) return fieldOf(typedOf(entry, work)).shown;
  if (!isWhole(shape, model)) return "";
  const screen = row.gone ? [] : row.values;
  return drawnTextOf(
    sampleOf({ english: entry.english, shape, model, language, screen }),
  );
}

/** The height of a row that is not open, which the list of every text places its rows by. */
export const CLOSED_ROW_HEIGHT = 56;

const TOKEN = /(\{\w+\}|<\/?\d+\/?>|#)/;

function Marked({ text }: { text: string }) {
  return (
    <>
      {text
        .split(TOKEN)
        .map((piece, at) =>
          at % 2 === 1 ? (
            <Val key={at}>{piece}</Val>
          ) : (
            <Fragment key={at}>{piece}</Fragment>
          ),
        )}
    </>
  );
}

function Pills({ row, entry, alike = [] }: TextRowProps) {
  return (
    <>
      {alike.length > 0 && entry.context !== null && (
        <Pill>{entry.context}</Pill>
      )}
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

function ClosedRow(props: TextRowProps) {
  const { entry, work, faded, onOpen } = props;
  const status = statusOf(entry, work);
  return (
    <button
      type="button"
      className={cn(
        "hover:bg-hover focus-visible:bg-hover border-edge flex w-full items-start gap-2.5 border-b px-4 py-2 text-left outline-none",
        faded && "opacity-60",
      )}
      style={{ height: CLOSED_ROW_HEIGHT }}
      onClick={onOpen}
    >
      <Dot status={status} />
      <span className="min-w-0 flex-1">
        <span className="block truncate font-medium">
          {shortEnglish(entry)}
        </span>
        <span
          className={cn(
            "text-muted-foreground block truncate text-[13px]",
            status === "none" && "opacity-55",
          )}
        >
          {shortTyped(props) || "Not translated"}
        </span>
      </span>
      <Pills {...props} />
    </button>
  );
}

function OpenRow(props: TextRowProps) {
  const { row, entry, alike = [], work, language, onType, onNext } = props;
  const whole = useRef<HTMLDivElement>(null);
  const top = useRef<HTMLDivElement>(null);
  const text = typedOf(entry, work);
  const shape = shapeOf(entry.english);
  const boxes = boxesOf(entry, work);
  const screen = row.gone ? [] : row.values;
  const [file, ...others] = entry.files;

  // A row taller than the list, with both its ends outside it, is left where
  // it is by the first call: the second brings its English into view.
  useEffect(() => {
    whole.current?.scrollIntoView?.({ block: "nearest" });
    top.current?.scrollIntoView?.({ block: "nearest" });
  }, []);

  return (
    <div
      ref={whole}
      role="group"
      aria-label={shortEnglish(entry)}
      className="border-primary/35 bg-card mx-2 my-1.5 flex flex-col gap-2.5 rounded-xl border p-3.5"
    >
      <div ref={top} className="flex scroll-mt-6 items-start gap-2.5">
        <Dot status={statusOf(entry, work)} />
        <p className="min-w-0 flex-1 text-[15px] font-semibold select-text">
          {shape ? (
            englishLines(entry.english, shape, screen).map((line) => (
              <span key={line} className="block">
                {line}
              </span>
            ))
          ) : (
            <Marked text={entry.english} />
          )}
        </p>
        <Pills {...props} />
      </div>
      {alike.length > 0 && (
        <p className="text-muted-foreground flex items-start gap-1.5 text-[13px]">
          <Copy className="mt-0.5 size-4 shrink-0" />
          {alikeLine(alike, !row.gone)}
        </p>
      )}
      {entry.notes.map((note) => (
        <p
          key={note}
          className="border-border bg-muted/40 flex items-start gap-2.5 rounded-lg border px-3 py-2 text-[13px]"
        >
          <Info className="text-muted-foreground mt-0.5 size-4 shrink-0" />
          {note}
        </p>
      ))}
      {shape && boxes ? (
        <CountedEditor
          entry={entry}
          shape={shape}
          model={boxes}
          language={language}
          screen={screen}
          onChange={onType}
          onNext={onNext}
        />
      ) : (
        <Editor
          entry={entry}
          text={text}
          language={language}
          values={screen[0]}
          onType={onType}
          onNext={onNext}
        />
      )}
      {shape && !boxes && (
        <p className="text-muted-foreground text-[13px]">
          Written with braces the boxes cannot hold. Clear the box to write it
          in boxes.
        </p>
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
        {!(shape && boxes) && (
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
