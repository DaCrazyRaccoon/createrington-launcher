import { i18n, type MessageDescriptor } from "@lingui/core";
import { msg, t } from "@lingui/core/macro";
import { useState, type MouseEvent } from "react";
import { Button, cn, Skeleton } from "@createrington/ui";
import { Server, Star } from "lucide-react";
import type { Instance } from "@/lib/instances";
import { modpackOf } from "@/lib/modpack";
import {
  iconOf,
  MOTD_LINES,
  motdLines,
  playersLine,
  SHOWN_HEADS,
  type ServerRow,
  type ServerState,
} from "@/lib/servers";
import { trackWidths } from "@/lib/track-widths";
import { ContentIcon } from "@/components/content-tiles";
import { Blocked } from "@/components/ui/blocked";
import { Hint } from "@/components/ui/hint";
import { ListRow } from "@/components/ui/list-row";
import { Pill, type PillTone } from "@/components/ui/pill";
import { StillImage } from "@/components/ui/still-image";
import { Motd } from "@/pages/servers/components/motd";
import { PlayerHead } from "@/components/player-head";

const STATE_LABELS: Record<ServerState, MessageDescriptor> = {
  online: msg`Online`,
  offline: msg`Offline`,
  unknown: msg({
    message: "Checking",
    comment: "Status of a server the launcher has not heard from yet",
  }),
};

const STATE_TONES: Record<ServerState, PillTone> = {
  online: "success",
  offline: "neutral",
  unknown: "neutral",
};

const LOADING_ROWS = 4;

const ROW = "group h-22";
const ROW_PADDING = 24;
const ROW_GAP = 14;
const COLUMNS = [
  { width: 56, grow: 0 },
  { width: 230 },
  { width: 188 },
  { width: 100, grow: 0 },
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

function ServerIcon({ row, onStar }: { row: ServerRow; onStar: () => void }) {
  const icon = iconOf(row);
  const name = row.name;
  const [failed, setFailed] = useState<string | null>(null);
  return (
    <span className="relative block size-14 shrink-0">
      {icon && failed !== icon ? (
        <StillImage
          src={icon}
          alt=""
          draggable={false}
          className="size-14 rounded-md [image-rendering:pixelated]"
          onError={() => setFailed(icon)}
        />
      ) : (
        <span className="bg-muted text-muted-foreground flex size-14 items-center justify-center rounded-md">
          <Server className="size-6" />
        </span>
      )}
      {row.starred && (
        <span
          aria-hidden="true"
          className="bg-card text-primary absolute -right-1.5 -bottom-1.5 grid size-5 place-items-center rounded-full transition-opacity group-hover:opacity-0"
        >
          <Star className="size-[13px] fill-current" />
        </span>
      )}
      <button
        type="button"
        aria-pressed={row.starred}
        aria-label={row.starred ? t`Unstar ${name}` : t`Star ${name}`}
        className={cn(
          "absolute inset-0 grid place-items-center rounded-md opacity-0 transition-opacity group-hover:opacity-100 focus-visible:opacity-100 focus-visible:outline-none",
          row.starred ? "text-primary" : "text-foreground",
        )}
        onClick={onStar}
      >
        <Star
          className={cn(
            "size-6 drop-shadow-[0_1px_3px_rgb(0_0_0/0.9)]",
            row.starred && "fill-current",
          )}
        />
      </button>
    </span>
  );
}

function ModpackChip({ instance }: { instance: Instance }) {
  const modpack = modpackOf(instance);
  return (
    <Pill tone="neutral" className="max-w-56 min-w-0 shrink pl-1">
      <ContentIcon
        sources={[modpack.icon, modpack.fallbackIcon]}
        className="size-3.5 rounded-xs"
      />
      <span className="truncate">{instance.name}</span>
    </Pill>
  );
}

function Details({
  row,
  instances,
}: {
  row: ServerRow;
  instances: Instance[];
}) {
  const lines = motdLines(row.status);
  const dimmed = row.status.state !== "online";
  return (
    <div className="flex min-w-0 flex-col gap-0.5">
      <div className="flex min-w-0 items-center gap-2">
        <span className="max-w-[65%] shrink-0 truncate text-[15px] leading-5 font-semibold">
          {row.name}
        </span>
        {instances.map((instance) => (
          <ModpackChip key={instance.id} instance={instance} />
        ))}
      </div>
      {lines.length > 0 ? (
        <Motd
          lines={lines}
          rows={MOTD_LINES}
          className={cn("text-[13px] leading-[18px]", dimmed && "opacity-50")}
        />
      ) : (
        <div className="text-muted-foreground flex h-9 flex-col text-[13px] leading-[18px]">
          <span className="truncate">{row.address}</span>
        </div>
      )}
    </div>
  );
}

function StatusCell({ row }: { row: ServerRow }) {
  const { status } = row;
  const shown =
    status.state === "online" ? status.players.slice(0, SHOWN_HEADS) : [];
  const line = playersLine(status);
  return (
    <div className="flex min-w-0 items-center gap-3">
      <Pill
        tone={STATE_TONES[status.state]}
        className="w-[68px] justify-center"
      >
        {i18n._(STATE_LABELS[status.state])}
      </Pill>
      <div className="flex h-[18px] min-w-0 items-center gap-1.5">
        {shown.length > 0 && (
          <span className="flex shrink-0 items-center -space-x-1.5">
            {shown.map((player, at) => (
              <Hint key={at} text={player.name} side="top">
                <span className="ring-card relative rounded-xs ring-2">
                  <PlayerHead
                    skinUrl={player.skinUrl}
                    className="size-[18px] rounded-xs"
                  />
                </span>
              </Hint>
            ))}
          </span>
        )}
        <span className="text-muted-foreground truncate text-xs tabular-nums">
          {line}
        </span>
      </div>
    </div>
  );
}

function JoinButton({
  reason,
  onJoin,
}: {
  reason: string | null;
  onJoin: () => void;
}) {
  return (
    <div className="flex justify-end">
      <Blocked reason={reason}>
        <Button variant="outline" size="sm" onClick={onJoin}>
          {t`Join`}
        </Button>
      </Blocked>
    </div>
  );
}

function LoadingRow() {
  return (
    <ListRow className={ROW} style={ROW_STYLE}>
      <Skeleton className="size-14 rounded-md" />
      <div className="flex flex-col gap-2">
        <Skeleton className="h-4 w-40" />
        <Skeleton className="h-3 w-64" />
        <Skeleton className="h-3 w-48" />
      </div>
      <Skeleton className="h-5 w-[68px] rounded-full" />
      <div />
    </ListRow>
  );
}

export function LoadingServerList() {
  return (
    <div className="@container" style={{ minWidth: TRACKS.minWidth }}>
      {Array.from({ length: LOADING_ROWS }, (_, index) => (
        <LoadingRow key={index} />
      ))}
    </div>
  );
}

interface ServerListProps {
  rows: ServerRow[];
  reason: string | null;
  instancesOf: (row: ServerRow) => Instance[];
  onStar: (row: ServerRow) => void;
  onJoin: (row: ServerRow) => void;
  onMenu: (row: ServerRow, event: MouseEvent) => void;
}

export function ServerList({
  rows,
  reason,
  instancesOf,
  onStar,
  onJoin,
  onMenu,
}: ServerListProps) {
  return (
    <ul className="@container" style={{ minWidth: TRACKS.minWidth }}>
      {rows.map((row) => (
        <ListRow
          as="li"
          key={row.key}
          data-row-key={row.key}
          className={ROW}
          style={ROW_STYLE}
          onContextMenu={(event) => onMenu(row, event)}
        >
          <ServerIcon row={row} onStar={() => onStar(row)} />
          <Details row={row} instances={instancesOf(row)} />
          <StatusCell row={row} />
          <JoinButton reason={reason} onJoin={() => onJoin(row)} />
        </ListRow>
      ))}
    </ul>
  );
}
