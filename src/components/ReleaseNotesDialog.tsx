import { useRef } from "react";
import {
  Button,
  cn,
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@createrington/ui";
import {
  ArrowUp,
  ChevronLeft,
  ChevronRight,
  Minus,
  Plus,
  RefreshCw,
  Wrench,
  type LucideIcon,
} from "lucide-react";
import icon from "../../src-tauri/icons/icon.png";
import type { ReleaseNotesView } from "../hooks/use-release-notes";
import { releaseDay, type NoteKind } from "../lib/notes";
import { keepOpenOnTitleBar } from "../lib/titleBar";

interface ReleaseNotesDialogProps {
  view: ReleaseNotesView;
}

const GROUPS: {
  kind: NoteKind;
  title: string;
  icon: LucideIcon;
  tone: string;
}[] = [
  { kind: "added", title: "Added", icon: Plus, tone: "text-success" },
  { kind: "improved", title: "Improved", icon: ArrowUp, tone: "text-primary" },
  { kind: "fixed", title: "Fixed", icon: Wrench, tone: "text-foreground/85" },
  {
    kind: "changed",
    title: "Changed",
    icon: RefreshCw,
    tone: "text-foreground/85",
  },
  { kind: "removed", title: "Removed", icon: Minus, tone: "text-destructive" },
];

export function ReleaseNotesDialog({ view }: ReleaseNotesDialogProps) {
  const content = useRef<HTMLDivElement>(null);
  const { notes, index } = view;
  const note = notes[Math.min(index, notes.length - 1)];
  if (!note) return null;

  const day = releaseDay(note.date);
  const isNewest = index <= 0;
  const isOldest = index >= notes.length - 1;

  return (
    <Dialog
      open={view.open}
      onOpenChange={(open) => {
        if (!open) view.close();
      }}
    >
      <DialogContent
        ref={content}
        className="flex h-[clamp(33.75rem,72%,50rem)] max-h-[calc(100%-6rem)] flex-col gap-0 p-0 text-sm outline-none sm:max-w-140"
        onInteractOutside={keepOpenOnTitleBar}
        onOpenAutoFocus={(event) => {
          event.preventDefault();
          content.current?.focus();
        }}
      >
        <DialogHeader className="border-border flex-row items-center gap-3 border-b py-3.5 pr-12 pl-5 text-left">
          <img
            src={icon}
            alt=""
            draggable={false}
            className="size-9 shrink-0"
          />
          <div className="min-w-0">
            <DialogDescription className="text-xs font-semibold tracking-wider uppercase">
              Release notes
            </DialogDescription>
            <DialogTitle>
              Createrington Launcher{" "}
              <span className="tabular-nums">{note.version}</span>
            </DialogTitle>
          </div>
        </DialogHeader>
        <div
          key={note.version}
          className="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto px-5 pt-4 pb-5"
        >
          {day && (
            <p className="text-muted-foreground text-xs">Released {day}</p>
          )}
          <p className="text-foreground/85 max-w-[65ch]">{note.summary}</p>
          {GROUPS.map((group) => {
            const changes = note.changes.filter(
              (change) => change.type === group.kind,
            );
            if (changes.length === 0) return null;
            return (
              <section key={group.kind}>
                <h3 className="text-muted-foreground mb-2 flex items-center gap-1.5 text-xs font-semibold tracking-wider uppercase">
                  <group.icon className={cn("size-3.5", group.tone)} />
                  {group.title}
                </h3>
                <ul className="flex flex-col gap-2.5">
                  {changes.map((change, position) => (
                    <li key={position}>
                      <p className="text-[13.5px] font-medium">
                        {change.title}
                      </p>
                      <p className="text-muted-foreground max-w-[65ch] text-[13px]">
                        {change.description}
                      </p>
                    </li>
                  ))}
                </ul>
              </section>
            );
          })}
        </div>
        <div className="border-border flex shrink-0 items-center gap-1 border-t py-2 pr-3 pl-5">
          <p className="text-muted-foreground mr-auto text-xs tabular-nums">
            {index + 1} of {notes.length}
          </p>
          <Button
            variant="ghost"
            size="sm"
            disabled={isOldest}
            onClick={() => view.goTo(index + 1)}
          >
            <ChevronLeft />
            Previous
          </Button>
          <Button
            variant="ghost"
            size="sm"
            disabled={isNewest}
            onClick={() => view.goTo(index - 1)}
          >
            Next
            <ChevronRight />
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
