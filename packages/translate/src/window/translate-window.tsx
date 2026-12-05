import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Button, Switch } from "@createrington/ui";
import {
  ChevronDown,
  ChevronRight,
  Download,
  MousePointerClick,
} from "lucide-react";
import type { Entry, Source } from "../catalogue";
import type { WindowLink } from "../link";
import { fileOf } from "../save";
import { numberLabel } from "../wording";
import {
  canBeTyped,
  changedIn,
  isLeftToDo,
  messagesOf,
  statusOf,
  translatedIn,
  withTyped,
  type Work,
} from "../work";
import { LanguageSelect } from "./language-select";
import { Caption, Count } from "./parts";
import { SavedDialog, type Saved } from "./saved-dialog";
import { groupsOf } from "./screen";
import { TextRow } from "./text-row";
import { useScreen } from "./use-screen";
import { reasonOf, useWork, type Keep } from "./use-work";

export interface Files {
  keep: Keep;
  /** Asks where to save the file of the language and writes it there. Answers the name it was saved under, `null` when nothing was saved. */
  save: (language: string, text: string) => Promise<string | null>;
  showSaved: () => Promise<void>;
  howToSend: () => Promise<void>;
  /** Where the file of a language lies in the repository, like `src/locales`. */
  folder: string;
}

export interface Loaded {
  source: Source;
  /** The work kept for the language. */
  work: Work;
}

export interface TranslateWindowProps {
  link: WindowLink;
  languages: readonly string[];
  language: string;
  loaded: Loaded | null;
  /** What went wrong when the texts or the kept work could not be read. */
  unread?: { error: unknown } | null;
  onRetry?: () => void;
  files: Files;
  onLanguage: (code: string) => void;
}

function Translating({
  link,
  languages,
  language,
  loaded,
  unread = null,
  onRetry,
  files,
  onLanguage,
}: TranslateWindowProps) {
  const current = loaded?.source.language === language ? loaded : null;
  const source = current?.source ?? null;
  const catalogue = source?.catalogue ?? null;
  const { work, change, failure } = useWork(
    language,
    current?.work ?? null,
    files.keep,
  );
  const [untranslatedOnly, setUntranslatedOnly] = useState(false);
  const [toggled, setToggled] = useState<ReadonlySet<string>>(new Set());
  const [saved, setSaved] = useState<Saved | null>(null);
  const [refused, setRefused] = useState<string | null>(null);

  const latest = useRef({ catalogue, work });
  useEffect(() => {
    latest.current = { catalogue, work };
  });
  const showAll = useCallback(() => {
    const now = latest.current;
    if (!now.catalogue) return;
    const changed = changedIn(now.catalogue, now.work);
    if (changed.length === 0) return;
    link.send({ type: "texts", messages: messagesOf(changed, now.work) });
  }, [link]);
  const { rows, picked, setPicked } = useScreen(link, language, showAll);
  useEffect(() => {
    if (current) showAll();
  }, [current, showAll]);

  const known = useMemo(
    () => (rows ?? []).filter((row) => catalogue?.has(row.id)),
    [rows, catalogue],
  );
  const groups = useMemo(() => groupsOf(known), [known]);
  const total = catalogue?.size ?? 0;
  const translated = useMemo(
    () => (catalogue ? translatedIn(catalogue, work) : 0),
    [catalogue, work],
  );
  const changed = catalogue ? changedIn(catalogue, work).length : 0;
  const trouble = refused ?? failure;

  function isListed(id: string): boolean {
    const entry = catalogue?.get(id);
    if (!entry) return false;
    return !untranslatedOnly || id === picked || isLeftToDo(entry, work);
  }

  function open(id: string) {
    setPicked(id);
    link.send({ type: "select", id });
  }

  function openNext(from: string) {
    const ids = groups.flatMap((group) =>
      group.rows.map((row) => row.id).filter(isListed),
    );
    const at = ids.indexOf(from);
    const after = [...ids.slice(at + 1), ...ids.slice(0, at)];
    const untranslated = after.find((id) => {
      const entry = catalogue?.get(id);
      return entry && canBeTyped(entry) && statusOf(entry, work) === "none";
    });
    open(untranslated ?? after[0] ?? from);
  }

  function type(entry: Entry, text: string) {
    const next = withTyped(work, entry, text);
    change(next);
    link.send({ type: "texts", messages: messagesOf([entry], next) });
  }

  function toggle(key: string) {
    setToggled((before) => {
      const next = new Set(before);
      if (!next.delete(key)) next.add(key);
      return next;
    });
  }

  function attempt(asked: Promise<unknown>) {
    asked.then(
      () => setRefused(null),
      (error: unknown) => setRefused(reasonOf(error)),
    );
  }

  async function saveAs(from: Source) {
    const file = await fileOf(from, work);
    const savedAs = await files.save(from.language, file.text);
    if (savedAs === null) return;
    setSaved({ ...file, savedAs, of: from.catalogue.size });
  }

  return (
    <div className="flex min-h-0 flex-1 flex-col text-sm">
      <div className="flex shrink-0 flex-col gap-3 px-4 pt-3.5 pb-3">
        <div className="flex items-center justify-between gap-2">
          <LanguageSelect
            languages={languages}
            language={language}
            onLanguage={onLanguage}
          />
          <Button
            size="sm"
            disabled={!source}
            onClick={() => source && attempt(saveAs(source))}
          >
            <Download />
            Save as…
          </Button>
        </div>
        <div className="text-muted-foreground flex items-center gap-2.5 text-xs tabular-nums">
          <div
            role="progressbar"
            aria-label="Translated"
            aria-valuemin={0}
            aria-valuemax={total}
            aria-valuenow={translated}
            className="bg-secondary h-1.5 flex-1 overflow-hidden rounded-full"
          >
            <div
              className="bg-primary h-full min-w-1.5 rounded-full"
              style={{ width: `${total ? (translated / total) * 100 : 0}%` }}
            />
          </div>
          {catalogue &&
            `${numberLabel(translated)} of ${numberLabel(total)} translated · ${Math.round((translated / Math.max(total, 1)) * 100)} %`}
        </div>
      </div>
      <div className="border-border flex h-10 shrink-0 items-center gap-5 border-b px-4">
        <h2 className="border-primary flex h-full items-center gap-1.5 border-b-2 px-0.5 pt-0.5 font-medium">
          On screen <Count>{known.length}</Count>
        </h2>
        <label className="text-muted-foreground ml-auto flex items-center gap-2 text-[13px]">
          <Switch
            checked={untranslatedOnly}
            onCheckedChange={setUntranslatedOnly}
          />
          Untranslated only
        </label>
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto">
        {unread !== null && catalogue === null ? (
          <div className="flex flex-col items-center gap-3 px-4 py-6 text-center text-[13px]">
            <p role="alert">{reasonOf(unread.error)}</p>
            <Button variant="outline" size="sm" onClick={onRetry}>
              Try again
            </Button>
          </div>
        ) : rows === null || catalogue === null ? (
          <p className="text-muted-foreground px-4 py-6 text-center text-[13px]">
            Waiting for the launcher&apos;s window
          </p>
        ) : (
          groups.map((group) => {
            const holdsPicked = group.rows.some((row) => row.id === picked);
            const closed =
              !holdsPicked && group.closed !== toggled.has(group.key);
            return (
              <section key={group.key} aria-label={group.label}>
                <button
                  type="button"
                  aria-expanded={!closed}
                  className="hover:bg-hover flex w-full items-center gap-2 px-4 pt-3.5 pb-1.5 text-left outline-none"
                  onClick={() => toggle(group.key)}
                >
                  {closed ? (
                    <ChevronRight className="text-muted-foreground size-3.5" />
                  ) : (
                    <ChevronDown className="text-muted-foreground size-3.5" />
                  )}
                  <Caption>{group.label}</Caption>
                  <Count>{group.rows.length}</Count>
                </button>
                {!closed &&
                  group.rows.map((row) => {
                    const entry = catalogue.get(row.id);
                    return (
                      entry &&
                      isListed(row.id) && (
                        <TextRow
                          key={row.id}
                          row={row}
                          entry={entry}
                          work={work}
                          language={language}
                          open={row.id === picked}
                          onOpen={() => open(row.id)}
                          onType={(text) => type(entry, text)}
                          onNext={() => openNext(row.id)}
                        />
                      )
                    );
                  })}
              </section>
            );
          })
        )}
      </div>
      <div className="bg-card border-border text-muted-foreground flex shrink-0 items-center gap-2 border-t px-4 py-2 text-xs">
        <MousePointerClick className="size-4 shrink-0" />
        <span className="min-w-0 flex-1 truncate">
          Alt + click a text in the launcher to open it here
        </span>
        {trouble !== null ? (
          <span role="alert" className="text-destructive truncate">
            {trouble}
          </span>
        ) : (
          changed > 0 && (
            <span className="shrink-0 tabular-nums">
              {numberLabel(changed)} changed, kept on this computer
            </span>
          )
        )}
      </div>
      <SavedDialog
        saved={saved}
        folder={files.folder}
        onShow={() => attempt(files.showSaved())}
        onHowTo={() => attempt(files.howToSend())}
        onClose={() => setSaved(null)}
      />
    </div>
  );
}

export function TranslateWindow(props: TranslateWindowProps) {
  return <Translating key={props.language} {...props} />;
}
