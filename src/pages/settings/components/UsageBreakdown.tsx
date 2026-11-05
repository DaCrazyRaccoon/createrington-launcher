import { useState, type ReactNode } from "react";
import { cn, Skeleton } from "@createrington/ui";
import {
  ChevronDown,
  ChevronUp,
  Coffee,
  Database,
  FileCog,
  FolderOpen,
  Package,
  Puzzle,
  ScrollText,
  type LucideIcon,
} from "lucide-react";
import { openInstanceFolder, type Instance } from "@/lib/instances";
import { modpackOf } from "@/lib/modpack";
import { sizeLabel } from "@/lib/saves";
import type { LogsUsage, StorageUsage } from "@/lib/storage";
import { showFailure } from "@/lib/toasts";
import { InstanceIcon } from "@/components/instance-icon";
import { IconButton } from "@/components/ui/icon-button";
import { Row } from "@/components/ui/row";

const INSTANCES_SHOWN = 4;

const INSTANCE_COLOURS = [
  "bg-chart-1",
  "bg-chart-2",
  "bg-chart-3",
  "bg-chart-4",
  "bg-chart-5",
];

const PARTS: {
  name: string;
  icon: LucideIcon;
  colour: string;
  of: (usage: StorageUsage | null, logs: LogsUsage | null) => number | null;
}[] = [
  {
    name: "Minecraft, libraries and assets",
    icon: Package,
    colour: "bg-foreground/70",
    of: (usage) => usage?.minecraft ?? null,
  },
  {
    name: "Java runtimes",
    icon: Coffee,
    colour: "bg-foreground/55",
    of: (usage) => usage?.java ?? null,
  },
  {
    name: "Mod loaders",
    icon: Puzzle,
    colour: "bg-foreground/40",
    of: (usage) => usage?.loaders ?? null,
  },
  {
    name: "Cache",
    icon: Database,
    colour: "bg-foreground/28",
    of: (usage) => usage?.cache ?? null,
  },
  {
    name: "Logs",
    icon: ScrollText,
    colour: "bg-foreground/18",
    of: (_, logs) => logs?.total ?? null,
  },
  {
    name: "Settings and history",
    icon: FileCog,
    colour: "bg-foreground/10",
    of: (usage) => usage?.data ?? null,
  },
];

interface UsageRow {
  key: string;
  colour: string;
  icon: ReactNode;
  name: string;
  size: number | null;
  folder: string | null;
}

interface UsageBreakdownProps {
  instances: Instance[] | null;
  usage: StorageUsage | null;
  logs: LogsUsage | null;
}

function rowsOf({ instances, usage, logs }: UsageBreakdownProps): UsageRow[] {
  const ofInstances = (instances ?? []).map((instance, index) => ({
    key: instance.id,
    colour: INSTANCE_COLOURS[index % INSTANCE_COLOURS.length] ?? "",
    icon: (
      <InstanceIcon modpack={modpackOf(instance)} className="size-5 rounded" />
    ),
    name: instance.name,
    size:
      usage?.instances.find((measured) => measured.id === instance.id)?.size ??
      null,
    folder: instance.id,
  }));
  const ofParts = PARTS.map(({ name, icon: Icon, colour, of }) => ({
    key: name,
    colour,
    icon: (
      <span className="flex size-5 items-center justify-center">
        <Icon className="text-muted-foreground size-4" />
      </span>
    ),
    name,
    size: of(usage, logs),
    folder: null,
  }));
  return [...ofInstances, ...ofParts];
}

function Size({ bytes }: { bytes: number | null }) {
  return (
    <span className="text-muted-foreground flex w-16 shrink-0 justify-end text-[13px] tabular-nums">
      {bytes === null ? <Skeleton className="h-3.5 w-12" /> : sizeLabel(bytes)}
    </span>
  );
}

function UsageLine({ row }: { row: UsageRow }) {
  const { colour, icon, name, size, folder } = row;

  return (
    <li className="flex h-9 items-center gap-2.5">
      <span className={cn("size-2.5 shrink-0 rounded-full", colour)} />
      {icon}
      <span className="min-w-0 flex-1 truncate">{name}</span>
      <Size bytes={size} />
      {folder ? (
        <IconButton
          label={`Open the folder of ${name}`}
          className="size-7"
          onClick={() => openInstanceFolder(folder).catch(showFailure)}
        >
          <FolderOpen />
        </IconButton>
      ) : (
        <span className="size-7 shrink-0" />
      )}
    </li>
  );
}

export function UsageBreakdown(props: UsageBreakdownProps) {
  const { usage, logs } = props;
  const [expanded, setExpanded] = useState(false);
  const rows = rowsOf(props);
  const total = usage && logs ? usage.total + logs.total : null;
  const instances = rows.filter((row) => row.folder !== null);
  const parts = rows.filter((row) => row.folder === null);
  const hidden = Math.max(0, instances.length - INSTANCES_SHOWN);
  const shown = expanded ? instances : instances.slice(0, INSTANCES_SHOWN);

  return (
    <div className="flex flex-col gap-3">
      <div className="flex h-9 items-center gap-2.5">
        <span className="min-w-0 flex-1 font-medium">Total</span>
        <Size bytes={total} />
        <span className="size-7 shrink-0" />
      </div>
      {total === null ? (
        <Skeleton className="h-2.5 w-full rounded-full" />
      ) : (
        <div className="bg-muted flex h-2.5 overflow-hidden rounded-full">
          {total > 0 &&
            rows.map(
              ({ key, colour, size }) =>
                size !== null &&
                size > 0 && (
                  <span
                    key={key}
                    className={cn("h-full shrink-0", colour)}
                    style={{ width: `${(size / total) * 100}%` }}
                  />
                ),
            )}
        </div>
      )}
      <ul className="flex flex-col">
        {shown.map((row) => (
          <UsageLine key={row.key} row={row} />
        ))}
        {hidden > 0 && (
          <li>
            <Row
              className="h-9 w-full justify-center gap-1 text-[13px] font-medium [&_svg]:size-3.5"
              onClick={() => setExpanded((now) => !now)}
            >
              {expanded ? "Show fewer" : `Show ${hidden} more`}
              {expanded ? (
                <ChevronUp className="text-muted-foreground" />
              ) : (
                <ChevronDown className="text-muted-foreground" />
              )}
            </Row>
          </li>
        )}
        {parts.map((row) => (
          <UsageLine key={row.key} row={row} />
        ))}
      </ul>
    </div>
  );
}
