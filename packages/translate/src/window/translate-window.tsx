import { useEffect, useMemo, useState } from "react";
import { Switch } from "@createrington/ui";
import { ChevronDown, ChevronRight, MousePointerClick } from "lucide-react";
import { translatedIn, type Catalogue } from "../catalogue";
import type { WindowLink } from "../link";
import { LanguageSelect } from "./language-select";
import { Caption, Count } from "./parts";
import { groupsOf, rowsAfter, type Row } from "./screen";
import { TextRow } from "./text-row";

export interface TranslateWindowProps {
  link: WindowLink;
  languages: readonly string[];
  language: string;
  catalogue: Catalogue | null;
  onLanguage: (code: string) => void;
}

const whole = new Intl.NumberFormat("en");

function useScreen(link: WindowLink, language: string) {
  const [rows, setRows] = useState<Row[] | null>(null);
  const [picked, setPicked] = useState<string | null>(null);

  useEffect(() => {
    const stop = link.listen((message) => {
      if (message.type === "screen") {
        setRows((before) => rowsAfter(before ?? [], message.texts));
      } else if (message.type === "picked") {
        setPicked(message.id);
      } else if (message.language !== language) {
        link.send({ type: "language", code: language });
      }
    });
    link.send({ type: "here" });
    link.send({ type: "language", code: language });
    const leave = () => link.send({ type: "bye" });
    window.addEventListener("pagehide", leave);
    return () => {
      window.removeEventListener("pagehide", leave);
      stop();
    };
  }, [link, language]);

  return { rows, picked, setPicked };
}

export function TranslateWindow({
  link,
  languages,
  language,
  catalogue,
  onLanguage,
}: TranslateWindowProps) {
  const { rows, picked, setPicked } = useScreen(link, language);
  const [untranslatedOnly, setUntranslatedOnly] = useState(false);
  const [toggled, setToggled] = useState<ReadonlySet<string>>(new Set());

  const known = useMemo(
    () => (rows ?? []).filter((row) => catalogue?.has(row.id)),
    [rows, catalogue],
  );
  const groups = useMemo(() => groupsOf(known), [known]);
  const total = catalogue?.size ?? 0;
  const translated = catalogue ? translatedIn(catalogue) : 0;

  function open(id: string) {
    setPicked(id);
    link.send({ type: "select", id });
  }

  function toggle(key: string) {
    setToggled((before) => {
      const next = new Set(before);
      if (!next.delete(key)) next.add(key);
      return next;
    });
  }

  return (
    <div className="flex min-h-0 flex-1 flex-col text-sm">
      <div className="flex shrink-0 flex-col gap-3 px-4 pt-3.5 pb-3">
        <LanguageSelect
          languages={languages}
          language={language}
          onLanguage={onLanguage}
        />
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
            `${whole.format(translated)} of ${whole.format(total)} translated · ${Math.round((translated / Math.max(total, 1)) * 100)} %`}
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
        {rows === null || catalogue === null ? (
          <p className="text-muted-foreground px-4 py-6 text-center text-[13px]">
            Waiting for the launcher&apos;s window
          </p>
        ) : (
          groups.map((group) => {
            const holdsPicked = group.rows.some((row) => row.id === picked);
            const closed =
              !holdsPicked && group.closed !== toggled.has(group.key);
            const shown = group.rows.filter(
              (row) =>
                !untranslatedOnly ||
                row.id === picked ||
                catalogue.get(row.id)?.translation === "",
            );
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
                  shown.map((row) => {
                    const entry = catalogue.get(row.id);
                    return (
                      entry && (
                        <TextRow
                          key={row.id}
                          row={row}
                          entry={entry}
                          open={row.id === picked}
                          onOpen={() => open(row.id)}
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
        Alt + click a text in the launcher to open it here
      </div>
    </div>
  );
}
