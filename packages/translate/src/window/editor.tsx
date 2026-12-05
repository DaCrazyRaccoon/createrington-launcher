import { useLayoutEffect, useRef, type KeyboardEvent } from "react";
import { TriangleAlert } from "lucide-react";
import type { Entry } from "../catalogue";
import { languageName } from "../languages";
import type { Values } from "../probe/record";
import { problemOf } from "../wording";
import { faultsOf } from "../problems.mjs";
import { madeOf } from "../work";
import { tokensOf, withToken, type Token } from "./putting-in";

interface EditorProps {
  entry: Entry;
  text: string;
  language: string;
  /** The values the launcher has for the text right now, when it shows it. */
  values: Values | undefined;
  onType: (text: string) => void;
  onNext: () => void;
}

const LONG_ENGLISH = 44;

export function Editor({
  entry,
  text,
  language,
  values,
  onType,
  onNext,
}: EditorProps) {
  const box = useRef<HTMLTextAreaElement>(null);
  const caret = useRef<number | null>(null);
  const tokens = tokensOf(entry.english);
  const faults = text === "" ? [] : faultsOf(entry.english, text);
  const made =
    values && text !== "" && Object.keys(values).length > 0
      ? madeOf(text, language, values)
      : null;

  useLayoutEffect(() => {
    if (caret.current === null) return;
    box.current?.setSelectionRange(caret.current, caret.current);
    caret.current = null;
  }, [text]);

  function put(token: Token) {
    const field = box.current;
    if (!field) return;
    const typed = withToken(
      text,
      field.selectionStart,
      field.selectionEnd,
      token,
    );
    caret.current = typed.caret;
    field.focus();
    onType(typed.text);
  }

  function onKeyDown(event: KeyboardEvent) {
    const typing = event.shiftKey || event.nativeEvent.isComposing;
    if (event.key !== "Enter" || typing) return;
    event.preventDefault();
    onNext();
  }

  return (
    <>
      <textarea
        ref={box}
        autoFocus
        value={text}
        rows={entry.english.length > LONG_ENGLISH ? 3 : 1}
        lang={language}
        placeholder={languageName(language)}
        aria-label={`${languageName(language)} translation`}
        aria-invalid={faults.length > 0}
        spellCheck={false}
        className="border-input bg-input/30 placeholder:text-muted-foreground/60 focus-visible:border-ring focus-visible:ring-ring/50 aria-invalid:border-destructive/60 field-sizing-content w-full resize-none rounded-md border px-2.5 py-1.5 outline-none focus-visible:ring-[3px]"
        onChange={(event) => onType(event.target.value)}
        onKeyDown={onKeyDown}
      />
      {tokens.length > 0 && (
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
      )}
      {made !== null && (
        <p className="text-muted-foreground text-[13px]">
          Makes <b className="text-foreground font-medium">{made}</b>
        </p>
      )}
      {faults.length > 0 && (
        <div
          role="status"
          className="border-destructive/35 bg-destructive/8 flex items-start gap-2.5 rounded-lg border px-3 py-2 text-[13px]"
        >
          <TriangleAlert className="text-destructive mt-0.5 size-4 shrink-0" />
          <div className="flex flex-col gap-1">
            {faults.map((fault) => (
              <p key={fault.kind}>{problemOf(fault)}</p>
            ))}
            <p className="text-muted-foreground">
              Kept here, and left out of the saved file until it is right.
            </p>
          </div>
        </div>
      )}
    </>
  );
}
