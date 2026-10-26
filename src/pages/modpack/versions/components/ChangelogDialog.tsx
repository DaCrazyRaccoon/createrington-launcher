import { useRef, useState } from "react";
import {
  Badge,
  cn,
  Dialog,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@createrington/ui";
import { DialogContent } from "@/components/ui/dialog";
import {
  ArrowRight,
  ArrowUp,
  Minus,
  Plus,
  type LucideIcon,
} from "lucide-react";
import {
  changedPart,
  hasChanges,
  isSwitchOnly,
  releaseDate,
  type ChangeKind,
} from "@/lib/changelog";
import { isCutOff } from "@/lib/cutOff";
import { openLink } from "@/lib/links";
import type { PackChange, PackRelease } from "@/lib/releases";
import { keepOpenOnTitleBar } from "@/lib/titleBar";
import { isWebLink } from "@/lib/webLink";
import { Hint } from "@/components/ui/hint";
import { Markdown } from "@/components/markdown";
import { VersionBadges } from "@/pages/modpack/versions/components/VersionBadges";

interface ChangelogDialogProps {
  release: PackRelease | null;
  installed: string | null;
  latest: string | null;
  onClose: () => void;
}

const GROUPS: {
  kind: ChangeKind;
  title: string;
  icon: LucideIcon;
  tone: string;
}[] = [
  { kind: "added", title: "Added", icon: Plus, tone: "text-success" },
  { kind: "updated", title: "Updated", icon: ArrowUp, tone: "text-primary" },
  { kind: "removed", title: "Removed", icon: Minus, tone: "text-destructive" },
];

function ModIcon({ change }: { change: PackChange }) {
  const [failed, setFailed] = useState(false);

  if (!change.iconUrl || failed) {
    return (
      <span className="bg-muted text-muted-foreground grid size-7 shrink-0 place-items-center rounded-md text-xs font-semibold">
        {change.name.charAt(0).toUpperCase()}
      </span>
    );
  }
  return (
    <img
      src={change.iconUrl}
      alt=""
      loading="lazy"
      draggable={false}
      className="bg-muted size-7 shrink-0 rounded-md object-cover"
      onError={() => setFailed(true)}
    />
  );
}

function FileLabel({ label }: { label: string }) {
  const text = useRef<HTMLSpanElement>(null);

  return (
    <Hint text={label} side="top" when={() => isCutOff(text.current)}>
      <span ref={text} className="truncate">
        {label}
      </span>
    </Hint>
  );
}

function UpdatedLabel({ previous, next }: { previous: string; next: string }) {
  const [before, after] = changedPart(previous, next);
  const beforeText = useRef<HTMLSpanElement>(null);
  const afterText = useRef<HTMLSpanElement>(null);

  return (
    <Hint
      text={`${previous} → ${next}`}
      side="top"
      when={() =>
        after !== next ||
        isCutOff(beforeText.current) ||
        isCutOff(afterText.current)
      }
    >
      <span className="flex min-w-0 items-center gap-1.5">
        <span ref={beforeText} className="truncate">
          {before}
        </span>
        <ArrowRight className="size-3 shrink-0" />
        <span ref={afterText} className="text-foreground/85 truncate">
          {after}
        </span>
      </span>
    </Hint>
  );
}

function ModLabel({ change, kind }: { change: PackChange; kind: ChangeKind }) {
  if (kind === "updated" && change.previousLabel !== null) {
    return <UpdatedLabel previous={change.previousLabel} next={change.label} />;
  }
  return <FileLabel label={change.label} />;
}

function ModRow({ change, kind }: { change: PackChange; kind: ChangeKind }) {
  const url = change.url && isWebLink(change.url) ? change.url : null;

  return (
    <li className="flex min-w-0 items-center gap-2.5">
      <ModIcon change={change} />
      <div className="min-w-0 flex-1 leading-tight">
        {url ? (
          <button
            type="button"
            className="keep-descenders block max-w-full cursor-pointer truncate text-left text-[13px] font-medium underline-offset-4 hover:underline"
            onClick={() => openLink(url).catch(() => undefined)}
          >
            {change.name}
          </button>
        ) : (
          <p className="keep-descenders truncate text-[13px] font-medium">
            {change.name}
          </p>
        )}
        <div className="text-muted-foreground flex min-w-0 items-center gap-1.5 text-xs tabular-nums">
          <ModLabel change={change} kind={kind} />
          {change.disabled && !isSwitchOnly(change) && (
            <Badge variant="outline" className="text-muted-foreground px-1.5">
              Disabled
            </Badge>
          )}
        </div>
      </div>
    </li>
  );
}

function subtitle(release: PackRelease): string {
  const date = releaseDate(release.releasedAt);
  const previous = release.changelog.previousVersion;
  if (date && previous) {
    return `Released ${date.toLocaleDateString()}, changes since ${previous}`;
  }
  if (date) return `Released ${date.toLocaleDateString()}`;
  if (previous) return `Changes since ${previous}`;
  return "The first version";
}

export function ChangelogDialog({
  release,
  installed,
  latest,
  onClose,
}: ChangelogDialogProps) {
  const [shown, setShown] = useState(release);
  if (release && release !== shown) setShown(release);
  if (!shown) return null;

  const changelog = shown.changelog;

  return (
    <Dialog
      open={release !== null}
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
    >
      <DialogContent
        size="reading"
        className="text-sm sm:max-w-160"
        onInteractOutside={keepOpenOnTitleBar}
      >
        <DialogHeader className="border-border gap-1.5 border-b py-4 pr-12 pl-5">
          <DialogTitle className="flex flex-wrap items-center gap-2">
            Version {shown.version}
            <VersionBadges
              version={shown.version}
              installed={installed}
              latest={latest}
            />
          </DialogTitle>
          <DialogDescription>{subtitle(shown)}</DialogDescription>
        </DialogHeader>
        <div className="flex min-h-0 flex-col gap-3.5 overflow-y-auto px-5 pt-4 pb-5">
          {changelog.notes && (
            <Markdown
              source={changelog.notes}
              className="text-foreground/85 max-w-[70ch]"
            />
          )}
          {changelog.previousVersion === null ? (
            <p className="text-muted-foreground text-xs">
              The first version. There is nothing to compare it with.
            </p>
          ) : (
            !hasChanges(changelog) && (
              <p className="text-muted-foreground text-xs">
                No mod was added, updated or removed.
              </p>
            )
          )}
          {GROUPS.map((group) => {
            const changes = changelog[group.kind];
            if (changes.length === 0) return null;
            return (
              <section key={group.kind}>
                <h3 className="text-muted-foreground mb-2 flex items-center gap-1.5 text-xs font-semibold tracking-wider uppercase">
                  <group.icon className={cn("size-3.5", group.tone)} />
                  {group.title} ({changes.length})
                </h3>
                <ul className="grid grid-cols-2 gap-x-5 gap-y-2">
                  {changes.map((change) => (
                    <ModRow
                      key={change.projectId}
                      change={change}
                      kind={group.kind}
                    />
                  ))}
                </ul>
              </section>
            );
          })}
        </div>
      </DialogContent>
    </Dialog>
  );
}
