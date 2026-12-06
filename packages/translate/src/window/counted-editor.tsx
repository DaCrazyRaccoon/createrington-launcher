import {
  Fragment,
  useLayoutEffect,
  useRef,
  useState,
  type KeyboardEvent,
} from "react";
import { fieldOf } from "../apostrophes";
import type { Entry } from "../catalogue";
import {
  countersOf,
  faultsOfCounted,
  formsIn,
  partsOf,
  previewOf,
  triesOf,
  withBox,
  wordsOf,
  writtenOf,
  type Counted,
  type Counting,
  type Preview,
  type Shape,
} from "../counted";
import { LAST, type NumberForm } from "../numbers";
import type { Values } from "../probe/record";
import { Caption, Faults, Made, Val } from "./parts";
import { tokensOf, withToken, type Token } from "./putting-in";

interface CountedEditorProps {
  entry: Entry;
  shape: Shape;
  model: Counted;
  language: string;
  /** The values the launcher has for the text right now, once for every place it shows it. */
  screen: readonly Values[];
  onChange: (model: Counted) => void;
  onNext: () => void;
}

interface Box {
  part: string | null;
  form: NumberForm;
}

const NUMBER: Token = { label: "#", open: "#", close: "" };

const keyOf = ({ part, form }: Box) => `${part ?? ""} ${form.key}`;
const named = (name: string) => `{${name}}`;

function nameOf({ part, form }: Box): string {
  const numbers = form.label === "" ? "" : ` for ${form.label}`;
  return part === null
    ? `The sentence${numbers}`
    : `Words for ${named(part)}${numbers}`;
}

function Line({ preview }: { preview: Preview | null }) {
  if (preview === null) return null;
  if (preview.kind === "makes") {
    return (
      <>
        Makes{" "}
        <b className="text-foreground font-medium">
          <Made text={preview.text} />
        </b>
        {preview.seen && " (on screen now)"}
      </>
    );
  }
  return (
    <>
      {preview.kind === "last"
        ? "Uses the last box: "
        : "Stays English until it is typed: "}
      <Made text={preview.text} />
    </>
  );
}

export function CountedEditor({
  entry,
  shape,
  model,
  language,
  screen,
  onChange,
  onNext,
}: CountedEditorProps) {
  const fields = useRef(new Map<string, HTMLTextAreaElement>());
  const last = useRef<Box | null>(null);
  const caret = useRef<{ box: string; at: number } | null>(null);
  const [inFile, setInFile] = useState(false);

  const counted: Counting = {
    english: entry.english,
    shape,
    model,
    language,
    screen,
  };
  const parts = partsOf(shape, model);
  const groups = [...parts, null].map((part) => ({
    part,
    forms: formsIn(counted, part),
  }));
  const boxes: Box[] = groups.flatMap(({ part, forms }) =>
    forms.map((form) => ({ part, form })),
  );
  const counters = countersOf(counted);
  const [seen] = screen;
  const tokens = [
    NUMBER,
    ...parts.map((name) => ({
      ...NUMBER,
      label: named(name),
      open: named(name),
    })),
    ...tokensOf(entry.english).filter(
      ({ open }) =>
        open !== named(model.by ?? "") &&
        !parts.some((name) => open === named(name)),
    ),
  ];
  const faults = faultsOfCounted(entry.english, shape, model);
  const faulty = new Set(
    faults.flatMap((fault) =>
      fault.kind === "box" ? [`${fault.part ?? ""} ${fault.form ?? LAST}`] : [],
    ),
  );
  const written = writtenOf(shape, model);
  const tries = triesOf(counted);

  const fieldIn = ({ part, form }: Box) =>
    fieldOf(wordsOf(model, part)[form.key] ?? "");

  useLayoutEffect(() => {
    if (caret.current === null) return;
    const { box, at } = caret.current;
    fields.current.get(box)?.setSelectionRange(at, at);
    caret.current = null;
  }, [model]);

  function put(token: Token) {
    const box =
      boxes.find((one) => last.current && keyOf(one) === keyOf(last.current)) ??
      boxes.find((one) => one.part === null);
    const field = box && fields.current.get(keyOf(box));
    if (!box || !field) return;
    const typed = withToken(
      field.value,
      field.selectionStart,
      field.selectionEnd,
      token,
    );
    caret.current = { box: keyOf(box), at: typed.caret };
    field.focus();
    const message = fieldIn(box).messageOf(typed.text);
    onChange(withBox(model, box.part, box.form.key, message));
  }

  function onKeyDown(event: KeyboardEvent, box: Box) {
    const typing = event.shiftKey || event.nativeEvent.isComposing;
    if (event.key !== "Enter" || typing) return;
    event.preventDefault();
    const after =
      boxes[boxes.findIndex((one) => keyOf(one) === keyOf(box)) + 1];
    if (after) fields.current.get(keyOf(after))?.focus();
    else onNext();
  }

  function placeholderOf({ part, form }: Box): string {
    if (part === null && model.by !== shape.english.by) return "";
    const english = wordsOf(shape.english, part);
    if (part !== null && Object.keys(english).length === 0) {
      return form.key === LAST ? "#" : "";
    }
    return english[form.key] ?? "";
  }

  return (
    <>
      {counters.length > 1 && (
        <>
          <div className="flex flex-wrap items-center gap-2.5 text-[13px]">
            The sentence changes with
            <span
              role="group"
              aria-label="The sentence changes with"
              className="border-input inline-flex overflow-hidden rounded-md border"
            >
              {counters.map((name) => (
                <button
                  key={name}
                  type="button"
                  aria-pressed={model.by === name}
                  className="text-muted-foreground hover:bg-hover aria-pressed:bg-selected aria-pressed:text-foreground px-2 py-0.5 font-mono text-xs"
                  onClick={() => onChange({ ...model, by: name })}
                >
                  {named(name)}
                </button>
              ))}
            </span>
          </div>
          {seen && (
            <p className="text-muted-foreground text-[13px]">
              On the launcher&apos;s screen now:{" "}
              {counters.map((name, at) => (
                <Fragment key={name}>
                  {at > 0 && ", "}
                  <Val>{named(name)}</Val> is {seen[name]}
                </Fragment>
              ))}
            </p>
          )}
        </>
      )}
      {groups.map(({ part, forms }) => (
        <div
          key={part ?? ""}
          role="group"
          aria-label={
            part === null ? "The sentence" : `Words for ${named(part)}`
          }
          className="flex flex-col gap-1"
        >
          <p className="mt-1 flex items-baseline gap-1.5 text-xs">
            {part !== null ? (
              <>
                <Caption>Words for</Caption>
                <Val>{named(part)}</Val>
              </>
            ) : model.by === null ? (
              <Caption>The sentence</Caption>
            ) : (
              <>
                <Caption>
                  {parts.length > 0 ? "The sentence, by" : "By"}
                </Caption>
                <Val>{named(model.by)}</Val>
              </>
            )}
            {part === null && model.by !== null && (
              <span className="text-muted-foreground"># is that number</span>
            )}
          </p>
          {forms.map((form) => {
            const box = { part, form };
            const key = keyOf(box);
            return (
              <div
                key={form.key}
                className={
                  form.label === ""
                    ? "flex flex-col gap-1"
                    : "grid grid-cols-[76px_1fr] items-center gap-x-2.5 gap-y-1"
                }
              >
                {form.label !== "" && (
                  <span
                    aria-hidden
                    className="text-muted-foreground text-right font-mono text-xs"
                  >
                    {form.label}
                  </span>
                )}
                <textarea
                  ref={(field) => {
                    if (field) fields.current.set(key, field);
                    else fields.current.delete(key);
                  }}
                  autoFocus={key === keyOf(boxes[0])}
                  value={fieldIn(box).shown}
                  rows={1}
                  lang={language}
                  placeholder={placeholderOf(box)}
                  aria-label={nameOf(box)}
                  aria-invalid={faulty.has(key)}
                  spellCheck={false}
                  className="border-input bg-input/30 placeholder:text-muted-foreground/60 focus-visible:border-ring focus-visible:ring-ring/50 aria-invalid:border-destructive/60 field-sizing-content w-full resize-none rounded-md border px-2.5 py-1.5 outline-none focus-visible:ring-[3px]"
                  onFocus={() => {
                    last.current = box;
                  }}
                  onChange={(event) => {
                    const message = fieldIn(box).messageOf(event.target.value);
                    onChange(withBox(model, part, form.key, message));
                  }}
                  onKeyDown={(event) => onKeyDown(event, box)}
                />
                <p className="text-muted-foreground col-start-2 min-h-5 text-[13px]">
                  <Line preview={previewOf(counted, part, form)} />
                </p>
              </div>
            );
          })}
        </div>
      ))}
      <div className="text-muted-foreground flex flex-wrap items-center gap-1.5 text-xs">
        Put in
        {tokens.map((token) => (
          <button
            key={token.label}
            type="button"
            className="border-input bg-secondary text-foreground hover:bg-selected h-6 rounded-md border px-2 font-mono text-xs"
            onClick={() => put(token)}
          >
            {token.label}
          </button>
        ))}
      </div>
      {tries.length > 0 && (
        <>
          <p className="mt-1 text-xs">
            <Caption>What it makes</Caption>
          </p>
          <dl className="grid grid-cols-[auto_1fr] gap-x-3 gap-y-1 text-[13px]">
            {tries.map(({ label, made }) => (
              <Fragment key={label}>
                <dt className="text-muted-foreground pt-px font-mono text-xs">
                  {label}
                </dt>
                <dd>
                  <Made text={made} />
                </dd>
              </Fragment>
            ))}
          </dl>
        </>
      )}
      <div>
        <button
          type="button"
          aria-expanded={inFile}
          className="text-muted-foreground hover:text-foreground text-xs underline underline-offset-[3px]"
          onClick={() => setInFile((shown) => !shown)}
        >
          {inFile ? "Hide the file's form" : "In the file"}
        </button>
      </div>
      {inFile && (
        <p
          lang={written === "" ? undefined : language}
          className="border-border bg-muted/40 text-muted-foreground rounded-lg border px-2.5 py-2 font-mono text-xs break-all select-text"
        >
          {written ||
            "Nothing yet: the last box of every group has to be filled."}
        </p>
      )}
      <Faults faults={faults} language={language} />
    </>
  );
}
