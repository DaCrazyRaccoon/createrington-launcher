import {
  Button,
  cn,
  Dialog,
  DialogDescription,
  DialogTitle,
} from "@createrington/ui";
import { Caption } from "@/components/ui/caption";
import { DialogBottom, DialogContent, DialogTop } from "@/components/ui/dialog";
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
import icon from "../../../src-tauri/icons/icon.png";
import type { ReleaseNotesView } from "@/screens/hooks/use-release-notes";
import { releaseDay, type ChangeKind } from "@/lib/notes";
import { keepOpenOnTitleBar } from "@/lib/titleBar";

interface ReleaseNotesDialogProps {
  view: ReleaseNotesView;
}

const GROUPS: {
  kind: ChangeKind;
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
        size="reading"
        className="text-sm sm:max-w-140"
        onInteractOutside={keepOpenOnTitleBar}
      >
        <DialogTop className="h-auto gap-3 py-3.5">
          <img
            src={icon}
            alt=""
            draggable={false}
            className="size-9 shrink-0"
          />
          <div className="min-w-0">
            <Caption as={DialogDescription}>Release notes</Caption>
            <DialogTitle>
              Createrington Launcher{" "}
              <span className="tabular-nums">{note.version}</span>
            </DialogTitle>
          </div>
        </DialogTop>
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
                <Caption as="h3" className="mb-2 flex items-center gap-1.5">
                  <group.icon className={cn("size-3.5", group.tone)} />
                  {group.title}
                </Caption>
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
        <DialogBottom>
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
        </DialogBottom>
      </DialogContent>
    </Dialog>
  );
}
