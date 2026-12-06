import { Fragment, useRef } from "react";
import { Input } from "@createrington/ui";
import {
  defaultRangeExtractor,
  useVirtualizer,
  type VirtualItem,
} from "@tanstack/react-virtual";
import { Search, X } from "lucide-react";
import type { Entry } from "../catalogue";
import type { Typed, Work } from "../work";
import { FILTERS, type Listing } from "./listing";
import { Picker } from "./picker";
import { rowOffScreen, type Row } from "./screen";
import { CLOSED_ROW_HEIGHT, TextRow } from "./text-row";

interface AllTextsProps {
  /** The texts the search and the filter keep, in the order of the file. */
  entries: readonly Entry[];
  listing: Listing;
  /** The texts that read the same in English as another one, each with the others. */
  alike: ReadonlyMap<string, readonly Entry[]>;
  work: Work;
  language: string;
  /** The rows of the texts the launcher shows right now, by id. */
  shown: ReadonlyMap<string, Row>;
  picked: string | null;
  onListing: (listing: Listing) => void;
  onOpen: (id: string) => void;
  onType: (entry: Entry, typed: Typed) => void;
  onNext: (from: string) => void;
}

const ROWS_DRAWN_AHEAD = 8;
const SEARCH = "Search the texts";

/** The room above each drawn row that the rows not drawn before it take. */
function gapsAbove(drawn: readonly VirtualItem[]): number[] {
  return drawn.map(
    (item, at) => item.start - (at === 0 ? 0 : drawn[at - 1].end),
  );
}

export function AllTexts({
  entries,
  listing,
  alike,
  work,
  language,
  shown,
  picked,
  onListing,
  onOpen,
  onType,
  onNext,
}: AllTextsProps) {
  const scroller = useRef<HTMLDivElement>(null);
  const search = useRef<HTMLInputElement>(null);
  const open = entries.findIndex((entry) => entry.id === picked);
  const rows = useVirtualizer({
    count: entries.length,
    getScrollElement: () => scroller.current,
    estimateSize: () => CLOSED_ROW_HEIGHT,
    getItemKey: (index) => entries[index].id,
    overscan: ROWS_DRAWN_AHEAD,
    // The open row stays drawn wherever the list is scrolled to: taken away,
    // it would lose the caret and the focus of the box being typed in.
    rangeExtractor: (range) => {
      const drawn = defaultRangeExtractor(range);
      if (open < 0 || drawn.includes(open)) return drawn;
      return [...drawn, open].sort((one, other) => one - other);
    },
  });

  // The rows lie one under the other, so the browser already keeps the list
  // in place when a row above closes: a second correction would move it away.
  rows.shouldAdjustScrollPositionOnItemSizeChange = () => false;
  const drawn = rows.getVirtualItems();
  const gaps = gapsAbove(drawn);
  const below = rows.getTotalSize() - (drawn[drawn.length - 1]?.end ?? 0);

  function list(next: Listing) {
    onListing(next);
    scroller.current?.scrollTo?.({ top: 0 });
  }

  return (
    <>
      <div className="border-border flex shrink-0 items-center gap-2 border-b px-4 py-2">
        <div className="relative min-w-0 flex-1">
          <Search className="text-muted-foreground pointer-events-none absolute top-1/2 left-2.5 size-4 -translate-y-1/2" />
          <Input
            ref={search}
            value={listing.query}
            placeholder={SEARCH}
            aria-label={SEARCH}
            spellCheck={false}
            className="h-8 w-full pr-8 pl-8 text-sm"
            onChange={(event) =>
              list({ ...listing, query: event.target.value })
            }
          />
          {listing.query !== "" && (
            <button
              type="button"
              aria-label="Clear the search"
              className="text-muted-foreground hover:text-foreground absolute top-1/2 right-1.5 -translate-y-1/2 p-1 [&_svg]:size-3.5"
              onClick={() => {
                list({ ...listing, query: "" });
                search.current?.focus();
              }}
            >
              <X />
            </button>
          )}
        </div>
        <Picker
          label="Filter"
          value={listing.filter}
          options={FILTERS}
          className="w-40 shrink-0"
          onPick={(filter) => list({ ...listing, filter })}
        />
      </div>
      <div
        ref={scroller}
        role="region"
        aria-label="Texts"
        className="min-h-0 flex-1 overflow-y-auto"
      >
        {entries.length === 0 ? (
          <p className="text-muted-foreground px-4 py-6 text-center text-[13px]">
            No text matches
          </p>
        ) : (
          <>
            {drawn.map((item, at) => {
              const entry = entries[item.index];
              return (
                <Fragment key={entry.id}>
                  {gaps[at] > 0 && <div style={{ height: gaps[at] }} />}
                  <div
                    ref={rows.measureElement}
                    data-index={item.index}
                    className="flow-root"
                  >
                    <TextRow
                      row={shown.get(entry.id) ?? rowOffScreen(entry.id)}
                      entry={entry}
                      alike={alike.get(entry.id)}
                      work={work}
                      language={language}
                      open={item.index === open}
                      onOpen={() => onOpen(entry.id)}
                      onType={(typed) => onType(entry, typed)}
                      onNext={() => onNext(entry.id)}
                    />
                  </div>
                </Fragment>
              );
            })}
            {below > 0 && <div style={{ height: below }} />}
          </>
        )}
      </div>
    </>
  );
}
