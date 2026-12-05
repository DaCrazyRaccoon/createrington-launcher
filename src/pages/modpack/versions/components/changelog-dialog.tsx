import { useRef, useState } from "react";
import { i18n, type MessageDescriptor } from "@lingui/core";
import { msg, t } from "@lingui/core/macro";
import { cn, Dialog, DialogDescription, DialogTitle } from "@createrington/ui";
import { useLastShown } from "@/hooks/use-last-shown";
import { Count } from "@/components/ui/count";
import { Caption } from "@/components/ui/caption";
import { DialogContent, DialogTop } from "@/components/ui/dialog";
import { Pill } from "@/components/ui/pill";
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
  type PackChangeKind,
} from "@/lib/changelog";
import { isCutOff } from "@/lib/cut-off";
import { dateLabel } from "@/lib/format";
import { openPage } from "@/components/open-page";
import type { PackChange, PackRelease } from "@/lib/releases";
import { keepOpenOnTitleBar } from "@/lib/title-bar";
import { isWebLink } from "@/lib/web-link";
import { Hint } from "@/components/ui/hint";
import { RichText } from "@/components/rich-text";
import { VersionBadges } from "@/pages/modpack/versions/components/version-badges";

interface ChangelogDialogProps {
  release: PackRelease | null;
  installed: string | null;
  latest: string | null;
  onClose: () => void;
}

const GROUPS: {
  kind: PackChangeKind;
  title: MessageDescriptor;
  icon: LucideIcon;
  tone: string;
}[] = [
  { kind: "added", title: msg`Added`, icon: Plus, tone: "text-success" },
  {
    kind: "updated",
    title: msg`Updated`,
    icon: ArrowUp,
    tone: "text-primary",
  },
  {
    kind: "removed",
    title: msg`Removed`,
    icon: Minus,
    tone: "text-destructive",
  },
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

function ModLabel({
  change,
  kind,
}: {
  change: PackChange;
  kind: PackChangeKind;
}) {
  if (kind === "updated" && change.previousLabel !== null) {
    return <UpdatedLabel previous={change.previousLabel} next={change.label} />;
  }
  return <FileLabel label={change.label} />;
}

function ModRow({
  change,
  kind,
}: {
  change: PackChange;
  kind: PackChangeKind;
}) {
  const url = change.url && isWebLink(change.url) ? change.url : null;

  return (
    <li className="flex min-w-0 items-center gap-2.5">
      <ModIcon change={change} />
      <div className="min-w-0 flex-1 leading-tight">
        {url ? (
          <button
            type="button"
            className="keep-descenders block max-w-full cursor-pointer truncate text-left text-[13px] font-medium underline-offset-4 hover:underline"
            onClick={() => openPage(url)}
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
            <Pill tone="neutral">{t`Disabled`}</Pill>
          )}
        </div>
      </div>
    </li>
  );
}

function subtitle(release: PackRelease): string {
  const date = releaseDate(release.releasedAt);
  const previous = release.changelog.previousVersion;
  const day = date ? dateLabel(date) : null;
  if (day && previous) return t`Released ${day}, changes since ${previous}`;
  if (day) return t`Released ${day}`;
  if (previous) return t`Changes since ${previous}`;
  return t`First version`;
}

export function ChangelogDialog({
  release,
  installed,
  latest,
  onClose,
}: ChangelogDialogProps) {
  const shown = useLastShown(release);
  if (!shown) return null;

  const changelog = shown.changelog;
  const version = shown.version;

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
        <DialogTop stacked>
          <DialogTitle className="flex flex-wrap items-center gap-2">
            {t`Version ${version}`}
            <VersionBadges
              version={shown.version}
              installed={installed}
              latest={latest}
            />
          </DialogTitle>
          <DialogDescription>{subtitle(shown)}</DialogDescription>
        </DialogTop>
        <div className="flex min-h-0 flex-col gap-3.5 overflow-y-auto px-5 pt-4 pb-5">
          {changelog.notes && (
            <RichText
              source={changelog.notes}
              format="markdown"
              site="createrington"
              className="text-foreground/85 max-w-[70ch]"
            />
          )}
          {changelog.previousVersion === null ? (
            <p className="text-muted-foreground text-xs">
              {t`No earlier version to compare with`}
            </p>
          ) : (
            !hasChanges(changelog) && (
              <p className="text-muted-foreground text-xs">{t`No mod changes`}</p>
            )
          )}
          {GROUPS.map((group) => {
            const changes = changelog[group.kind];
            if (changes.length === 0) return null;
            return (
              <section key={group.kind}>
                <Caption as="h3" className="mb-2 flex items-center gap-1.5">
                  <group.icon className={cn("size-3.5", group.tone)} />
                  {i18n._(group.title)}
                  <Count>{changes.length}</Count>
                </Caption>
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
