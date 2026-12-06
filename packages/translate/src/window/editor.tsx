import { useLayoutEffect, useRef, type KeyboardEvent } from "react";
import { fieldOf } from "../apostrophes";
import type { Entry } from "../catalogue";
import { languageName } from "../languages";
import type { Values } from "../probe/record";
import { madeOf } from "../made";
import { faultsOf } from "../problems.mjs";
import { Faults } from "./parts";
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
  const field = fieldOf(text);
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
    const area = box.current;
    if (!area) return;
    const typed = withToken(
      field.shown,
      area.selectionStart,
      area.selectionEnd,
      token,
    );
    caret.current = typed.caret;
    area.focus();
    onType(field.messageOf(typed.text));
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
        value={field.shown}
        rows={entry.english.length > LONG_ENGLISH ? 3 : 1}
        lang={language}
        placeholder={languageName(language)}
        aria-label={`${languageName(language)} translation`}
        aria-invalid={faults.length > 0}
        spellCheck={false}
        className="border-input bg-input/30 placeholder:text-muted-foreground/60 focus-visible:border-ring focus-visible:ring-ring/50 aria-invalid:border-destructive/60 field-sizing-content w-full resize-none rounded-md border px-2.5 py-1.5 outline-none focus-visible:ring-[3px]"
        onChange={(event) => onType(field.messageOf(event.target.value))}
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
      <Faults faults={faults} language={language} />
    </>
  );
}
