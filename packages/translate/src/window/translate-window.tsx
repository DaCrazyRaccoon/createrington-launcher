import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Button, Switch } from "@createrington/ui";
import { Download, FolderOpen, MousePointerClick } from "lucide-react";
import { alikeIn, type Entry, type Source } from "../catalogue";
import type { WindowLink } from "../link";
import {
  fileRead,
  isRefused,
  takingOf,
  type PickedFile,
  type Taking,
} from "../open";
import { fileOf } from "../save";
import { numberLabel } from "../wording";
import {
  changedIn,
  isLeftToDo,
  messagesOf,
  statusOf,
  translatedIn,
  withTyped,
  type Typed,
  type Work,
} from "../work";
import { languageName } from "../languages";
import { AllTexts } from "./all-texts";
import { EVERYTHING, listedIn, nextIn, type Listing } from "./listing";
import { OnScreen } from "./on-screen";
import { OpenDialog, type Picked } from "./open-dialog";
import { Count } from "./parts";
import { Picker } from "./picker";
import { SavedDialog, type Saved } from "./saved-dialog";
import { groupsOf } from "./screen";
import { Tab, TabBar, TabPanel, Tabs } from "./tabs";
import { useScreen } from "./use-screen";
import { reasonOf, useWork, type Keep } from "./use-work";

export interface Files {
  keep: Keep;
  /** Asks which `.po` file to continue from and reads it. Answers `null` when none was picked. */
  open: () => Promise<PickedFile | null>;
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

type Listed = "screen" | "all";

function Waiting({ children }: { children: string }) {
  return (
    <p className="text-muted-foreground px-4 py-6 text-center text-[13px]">
      {children}
    </p>
  );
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
  const [tab, setTab] = useState<Listed>("screen");
  const [listing, setListing] = useState<Listing>(EVERYTHING);
  const [untranslatedOnly, setUntranslatedOnly] = useState(false);
  const [toggled, setToggled] = useState<ReadonlySet<string>>(new Set());
  const [saved, setSaved] = useState<Saved | null>(null);
  const [opening, setOpening] = useState<Picked | null>(null);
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
  const shown = useMemo(
    () => new Map(known.map((row) => [row.id, row])),
    [known],
  );
  const listed = useMemo(
    () =>
      catalogue && tab === "all"
        ? listedIn(catalogue, work, listing, picked)
        : [],
    [catalogue, tab, work, listing, picked],
  );
  const alike = useMemo(
    () => (catalogue ? alikeIn(catalogue) : new Map<string, Entry[]>()),
    [catalogue],
  );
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

  function open(id: string | null) {
    setPicked(id);
    link.send({ type: "select", id });
  }

  function list(next: Listing) {
    setListing(next);
    if (picked !== null) open(null);
  }

  function openNext(from: string) {
    const ids =
      tab === "all"
        ? listed.map((entry) => entry.id)
        : groups.flatMap((group) =>
            group.rows.map((row) => row.id).filter(isListed),
          );
    const next = nextIn(ids, from, (id) => {
      const entry = catalogue?.get(id);
      return entry !== undefined && statusOf(entry, work) === "none";
    });
    open(next);
  }

  function type(entry: Entry, typed: Typed) {
    const next = withTyped(work, entry, typed);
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

  async function openFile(from: Source) {
    const file = await files.open();
    if (file === null) return;
    const read = await fileRead(file, from, languages);
    setOpening(
      isRefused(read)
        ? read
        : { ...read, taking: takingOf(from.catalogue, work, read) },
    );
  }

  function take(taking: Taking) {
    change(taking.work);
    link.send({
      type: "texts",
      messages: messagesOf(taking.changed, taking.work),
    });
    setOpening(null);
  }

  return (
    <div className="flex min-h-0 flex-1 flex-col text-sm">
      <div className="flex shrink-0 flex-col gap-3 px-4 pt-3.5 pb-3">
        <div className="flex items-center justify-between gap-2">
          <Picker
            label="Language"
            value={language}
            options={languages.map((code) => ({
              key: code,
              label: languageName(code),
            }))}
            className="w-44"
            onPick={onLanguage}
          />
          <div className="flex shrink-0 items-center gap-2">
            <Button
              variant="outline"
              size="sm"
              disabled={!source}
              onClick={() => source && attempt(openFile(source))}
            >
              <FolderOpen />
              Open…
            </Button>
            <Button
              size="sm"
              disabled={!source}
              onClick={() => source && attempt(saveAs(source))}
            >
              <Download />
              Save as…
            </Button>
          </div>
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
      <Tabs
        value={tab}
        onValueChange={setTab}
        className="flex min-h-0 flex-1 flex-col gap-0"
      >
        <div className="border-border flex h-10 shrink-0 items-center border-b px-4">
          <TabBar>
            <Tab value="screen">
              On screen <Count>{known.length}</Count>
            </Tab>
            <Tab value="all">
              All texts <Count>{numberLabel(total)}</Count>
            </Tab>
          </TabBar>
          {tab === "screen" && (
            <label className="text-muted-foreground ml-auto flex items-center gap-2 text-[13px]">
              <Switch
                checked={untranslatedOnly}
                onCheckedChange={setUntranslatedOnly}
              />
              Untranslated only
            </label>
          )}
        </div>
        {unread !== null && catalogue === null ? (
          <div className="flex flex-col items-center gap-3 px-4 py-6 text-center text-[13px]">
            <p role="alert">{reasonOf(unread.error)}</p>
            <Button variant="outline" size="sm" onClick={onRetry}>
              Try again
            </Button>
          </div>
        ) : (
          <>
            <TabPanel value="screen">
              {rows === null || catalogue === null ? (
                <Waiting>Waiting for the launcher&apos;s window</Waiting>
              ) : (
                <OnScreen
                  groups={groups}
                  catalogue={catalogue}
                  alike={alike}
                  work={work}
                  language={language}
                  picked={picked}
                  toggled={toggled}
                  isListed={isListed}
                  onToggle={toggle}
                  onOpen={open}
                  onType={type}
                  onNext={openNext}
                />
              )}
            </TabPanel>
            <TabPanel value="all">
              {catalogue === null ? (
                <Waiting>Reading the texts</Waiting>
              ) : (
                <AllTexts
                  entries={listed}
                  listing={listing}
                  alike={alike}
                  work={work}
                  language={language}
                  shown={shown}
                  picked={picked}
                  onListing={list}
                  onOpen={open}
                  onType={type}
                  onNext={openNext}
                />
              )}
            </TabPanel>
          </>
        )}
      </Tabs>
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
      <OpenDialog
        picked={opening}
        onTake={take}
        onClose={() => setOpening(null)}
      />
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
