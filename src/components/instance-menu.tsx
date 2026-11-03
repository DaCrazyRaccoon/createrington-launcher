import { useState, type ReactNode } from "react";
import { Popover, PopoverContent, PopoverTrigger } from "@createrington/ui";
import { Check, ChevronRight } from "lucide-react";
import type { LibraryEntry } from "@/pages/library/hooks/use-library";
import { nameMatches } from "@/lib/library";
import { InstanceIcon } from "@/components/instance-icon";
import { StatusDot } from "@/components/status-dot";
import { Hint } from "@/components/ui/hint";
import { SearchField } from "@/components/ui/search-field";

interface InstanceMenuProps {
  entries: LibraryEntry[] | null;
  current: string | null;
  open: boolean;
  hint: string;
  showHint: () => boolean;
  onOpenChange: (open: boolean) => void;
  onOpen: (id: string) => void;
  onOpenLibrary: () => void;
  children: ReactNode;
}

const SEARCH_ABOVE = 6;

function statusOf(entry: LibraryEntry): string {
  const state =
    entry.progress === null
      ? entry.summary
      : `${entry.summary} ${entry.progress}%`;
  return entry.game ? `${entry.game} · ${state}` : state;
}

export function InstanceMenu({
  entries,
  current,
  open,
  hint,
  showHint,
  onOpenChange,
  onOpen,
  onOpenLibrary,
  children,
}: InstanceMenuProps) {
  const [search, setSearch] = useState("");
  const searchable = (entries?.length ?? 0) > SEARCH_ABOVE;
  const shown = (entries ?? []).filter(
    (entry) => !searchable || nameMatches(entry.name, search),
  );

  function changeOpen(next: boolean) {
    if (!next) setSearch("");
    onOpenChange(next);
  }

  function choose(id: string) {
    changeOpen(false);
    onOpen(id);
  }

  return (
    <Popover open={open} onOpenChange={changeOpen}>
      <Hint text={hint} side="right" when={() => !open && showHint()}>
        <PopoverTrigger asChild>{children}</PopoverTrigger>
      </Hint>
      <PopoverContent
        aria-label="Instances"
        side="bottom"
        align="start"
        sideOffset={4}
        collisionPadding={8}
        className="bg-card flex w-75 flex-col gap-1 rounded-lg p-2 text-sm"
      >
        {searchable && (
          <SearchField
            autoFocus
            value={search}
            label="Search the instances"
            className="mb-1"
            onChange={setSearch}
          />
        )}
        <ul className="flex max-h-[274px] flex-col gap-0.5 overflow-y-auto">
          {shown.map((entry) => (
            <li key={entry.id} className="shrink-0">
              <button
                type="button"
                aria-current={entry.id === current || undefined}
                className="group/art aria-[current]:bg-selected flex h-11 w-full items-center gap-2.5 rounded-md px-1.5 text-left hover:bg-hover focus-ring-inset"
                onClick={() => choose(entry.id)}
              >
                <InstanceIcon
                  modpack={entry.modpack}
                  className="size-8 rounded-md"
                />
                <span className="min-w-0 flex-1 leading-tight">
                  <span className="keep-descenders block truncate text-[13.5px] font-medium">
                    {entry.name}
                  </span>
                  <span className="text-muted-foreground flex items-center gap-1.5 text-xs">
                    <StatusDot tone={entry.tone} />
                    <span className="truncate">{statusOf(entry)}</span>
                  </span>
                </span>
                {entry.id === current && (
                  <Check className="mr-0.5 size-4 shrink-0" />
                )}
              </button>
            </li>
          ))}
          {entries !== null && shown.length === 0 && (
            <li className="text-muted-foreground py-3 text-center">
              No instance matches
            </li>
          )}
          {entries === null && <li className="h-11" />}
        </ul>
        <div aria-hidden className="bg-border -mx-2 h-px" />
        <button
          type="button"
          className="flex h-8 w-full items-center justify-center gap-1 rounded-md text-[13px] font-medium hover:bg-hover focus-ring-inset [&_svg]:size-3.5"
          onClick={() => {
            changeOpen(false);
            onOpenLibrary();
          }}
        >
          Open library
          <ChevronRight className="text-muted-foreground" />
        </button>
      </PopoverContent>
    </Popover>
  );
}
