import { ChevronDown, ChevronRight } from "lucide-react";
import type { Catalogue, Entry } from "../catalogue";
import type { Typed, Work } from "../work";
import { Caption, Count } from "./parts";
import type { Group } from "./screen";
import { TextRow } from "./text-row";

interface OnScreenProps {
  groups: readonly Group[];
  catalogue: Catalogue;
  /** The texts that read the same in English as another one, each with the others. */
  alike: ReadonlyMap<string, readonly Entry[]>;
  work: Work;
  language: string;
  picked: string | null;
  /** The groups whose open or closed state was turned round by hand. */
  toggled: ReadonlySet<string>;
  isListed: (id: string) => boolean;
  onToggle: (key: string) => void;
  onOpen: (id: string) => void;
  onType: (entry: Entry, typed: Typed) => void;
  onNext: (from: string) => void;
}

export function OnScreen({
  groups,
  catalogue,
  alike,
  work,
  language,
  picked,
  toggled,
  isListed,
  onToggle,
  onOpen,
  onType,
  onNext,
}: OnScreenProps) {
  return (
    <div className="min-h-0 flex-1 overflow-y-auto">
      {groups.map((group) => {
        const holdsPicked = group.rows.some((row) => row.id === picked);
        const closed = !holdsPicked && group.closed !== toggled.has(group.key);
        return (
          <section key={group.key} aria-label={group.label}>
            <button
              type="button"
              aria-expanded={!closed}
              className="hover:bg-hover flex w-full items-center gap-2 px-4 pt-3.5 pb-1.5 text-left outline-none"
              onClick={() => onToggle(group.key)}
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
                      alike={alike.get(row.id)}
                      work={work}
                      language={language}
                      open={row.id === picked}
                      faded={row.gone}
                      onOpen={() => onOpen(row.id)}
                      onType={(typed) => onType(entry, typed)}
                      onNext={() => onNext(row.id)}
                    />
                  )
                );
              })}
          </section>
        );
      })}
    </div>
  );
}
