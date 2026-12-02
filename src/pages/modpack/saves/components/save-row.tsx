import { i18n, type MessageDescriptor } from "@lingui/core";
import { msg, t } from "@lingui/core/macro";
import { useRef, useState, type ReactNode } from "react";
import {
  Button,
  cn,
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  Skeleton,
  Spinner,
} from "@createrington/ui";
import { Earth, Ellipsis } from "lucide-react";
import type { SaveWork } from "@/pages/modpack/saves/hooks/use-saves";
import { isCutOff } from "@/lib/cut-off";
import { trackWidths } from "@/lib/track-widths";
import { IconButton } from "@/components/ui/icon-button";
import { Blocked } from "@/components/ui/blocked";
import { Hint } from "@/components/ui/hint";
import { ListRow } from "@/components/ui/list-row";
import { StillImage } from "@/components/ui/still-image";

export const CHANGING_HINT = msg`A world is being changed`;
const LOADING_ROWS = 4;

const WORK_LINES: Record<SaveWork, MessageDescriptor> = {
  "backing-up": msg`Backing up`,
  duplicating: msg`Duplicating`,
  restoring: msg`Restoring`,
};

const ROW = "h-20";
const ROW_PADDING = 24;
const ROW_GAP = 12;
const COLUMNS = [
  { width: 56, grow: 0 },
  { width: 150 },
  { width: 120, grow: 0.4 },
  { width: 120, grow: 0.4 },
  { width: 132, grow: 0 },
];
const TRACKS = trackWidths(
  COLUMNS,
  2 * ROW_PADDING + (COLUMNS.length - 1) * ROW_GAP,
);
const ROW_STYLE = {
  gridTemplateColumns: TRACKS.widths.join(" "),
  columnGap: ROW_GAP,
  paddingInline: ROW_PADDING,
};

export function SaveRow({
  rowKey,
  children,
}: {
  rowKey: string;
  children: ReactNode;
}) {
  return (
    <ListRow as="li" data-row-key={rowKey} className={ROW} style={ROW_STYLE}>
      {children}
    </ListRow>
  );
}

export function SaveRows({ children }: { children: ReactNode }) {
  return (
    <ul className="@container" style={{ minWidth: TRACKS.minWidth }}>
      {children}
    </ul>
  );
}

export function WorldIcon({ url }: { url: string | null }) {
  const [failed, setFailed] = useState<string | null>(null);
  return url && failed !== url ? (
    <StillImage
      src={url}
      alt=""
      draggable={false}
      className="ring-edge size-14 rounded-md object-cover ring-1"
      onError={() => setFailed(url)}
    />
  ) : (
    <span className="bg-muted text-muted-foreground flex size-14 items-center justify-center rounded-md">
      <Earth className="size-6" />
    </span>
  );
}

export function CutOffName({
  name,
  folder,
}: {
  name: string;
  folder?: string;
}) {
  const text = useRef<HTMLSpanElement>(null);
  return (
    <div className="flex min-w-0 items-baseline gap-2">
      <Hint text={name} side="top" when={() => isCutOff(text.current)}>
        <span
          ref={text}
          className="min-w-0 shrink truncate text-[15px] leading-5 font-semibold"
        >
          {name}
        </span>
      </Hint>
      {folder && (
        <span className="text-muted-foreground min-w-0 shrink-[2] truncate text-xs">
          {folder}
        </span>
      )}
    </div>
  );
}

export function TwoLines({
  top,
  bottom,
  bottomClassName,
}: {
  top: ReactNode;
  bottom: ReactNode;
  bottomClassName?: string;
}) {
  return (
    <div className="flex min-w-0 flex-col gap-0.5">
      <span className="truncate text-[13px] leading-[18px] tabular-nums">
        {top}
      </span>
      <span
        className={cn(
          "text-muted-foreground flex h-4 min-w-0 items-center gap-1 truncate text-xs tabular-nums",
          bottomClassName,
        )}
      >
        {bottom}
      </span>
    </div>
  );
}

export function Working({ work }: { work: SaveWork }) {
  return (
    <>
      <Spinner className="size-3 shrink-0" />
      <span className="truncate">{i18n._(WORK_LINES[work])}</span>
    </>
  );
}

export function RowButton({
  label,
  ariaLabel,
  reason,
  onClick,
}: {
  label: string;
  ariaLabel: string;
  reason: string | null;
  onClick: () => void;
}) {
  return (
    <Blocked reason={reason}>
      <Button
        variant="outline"
        size="sm"
        aria-label={ariaLabel}
        className="min-w-24"
        onClick={onClick}
      >
        {label}
      </Button>
    </Blocked>
  );
}

export function RowMenu({
  name,
  children,
}: {
  name: string;
  children: ReactNode;
}) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <IconButton label={t`Actions for ${name}`} className="size-8">
          <Ellipsis />
        </IconButton>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="min-w-48">
        {children}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

function LoadingRow() {
  return (
    <ListRow className={ROW} style={ROW_STYLE}>
      <Skeleton className="size-14 rounded-md" />
      <div className="flex flex-col gap-2">
        <Skeleton className="h-4 w-40" />
        <Skeleton className="h-4 w-32 rounded-full" />
      </div>
      <Skeleton className="h-3.5 w-24" />
      <Skeleton className="h-3.5 w-16" />
      <div />
    </ListRow>
  );
}

export function LoadingRows() {
  return (
    <div
      aria-busy="true"
      className="@container"
      style={{ minWidth: TRACKS.minWidth }}
    >
      {Array.from({ length: LOADING_ROWS }, (_, index) => (
        <LoadingRow key={index} />
      ))}
    </div>
  );
}
