import { useState, type ReactNode } from "react";
import { cn, Skeleton } from "@createrington/ui";
import { i18n, type MessageDescriptor } from "@lingui/core";
import { msg, t } from "@lingui/core/macro";
import {
  Boxes,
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
import { sizeLabel } from "@/lib/format";
import type { LogsUsage, StorageUsage } from "@/lib/storage";
import { showFailure } from "@/components/toasts/show";
import { InstanceIcon } from "@/components/instance-icon";
import { Count } from "@/components/ui/count";
import { IconButton } from "@/components/ui/icon-button";
import { Row } from "@/components/ui/row";

const MODPACKS_COLOUR = "bg-primary/60";
const INSTANCE_COLOURS = [
  "bg-primary/60",
  "bg-primary/45",
  "bg-primary/32",
  "bg-primary/22",
  "bg-primary/14",
];

const PARTS: {
  key: string;
  name: MessageDescriptor;
  icon: LucideIcon;
  colour: string;
  of: (usage: StorageUsage | null, logs: LogsUsage | null) => number | null;
}[] = [
  {
    key: "minecraft",
    name: msg`Minecraft, libraries and assets`,
    icon: Package,
    colour: "bg-foreground/40",
    of: (usage) => usage?.minecraft ?? null,
  },
  {
    key: "java",
    name: msg`Java runtimes`,
    icon: Coffee,
    colour: "bg-foreground/30",
    of: (usage) => usage?.java ?? null,
  },
  {
    key: "loaders",
    name: msg`Loaders`,
    icon: Puzzle,
    colour: "bg-foreground/22",
    of: (usage) => usage?.loaders ?? null,
  },
  {
    key: "cache",
    name: msg`Cache`,
    icon: Database,
    colour: "bg-foreground/16",
    of: (usage) => usage?.cache ?? null,
  },
  {
    key: "logs",
    name: msg`Logs`,
    icon: ScrollText,
    colour: "bg-foreground/11",
    of: (_, logs) => logs?.total ?? null,
  },
  {
    key: "data",
    name: msg`Settings and history`,
    icon: FileCog,
    colour: "bg-foreground/7",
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
  failed: boolean;
}

function instanceRowsOf({ instances, usage }: UsageBreakdownProps): UsageRow[] {
  return (instances ?? []).map((instance, index) => ({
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
}

function partRowsOf({ usage, logs }: UsageBreakdownProps): UsageRow[] {
  return PARTS.map(({ key, name, icon: Icon, colour, of }) => ({
    key,
    colour,
    icon: <PartIcon icon={Icon} />,
    name: i18n._(name),
    size: of(usage, logs),
    folder: null,
  }));
}

function sumOf(rows: UsageRow[]): number | null {
  let sum = 0;
  for (const row of rows) {
    if (row.size === null) return null;
    sum += row.size;
  }
  return sum;
}

function PartIcon({ icon: Icon }: { icon: LucideIcon }) {
  return (
    <span className="flex size-5 shrink-0 items-center justify-center">
      <Icon className="text-muted-foreground size-4" />
    </span>
  );
}

function Size({ bytes, failed }: { bytes: number | null; failed: boolean }) {
  return (
    <span className="text-muted-foreground flex w-16 shrink-0 justify-end text-[13px] tabular-nums">
      {bytes !== null ? (
        sizeLabel(bytes)
      ) : failed ? (
        t({ message: "Unknown", comment: "A size that could not be measured" })
      ) : (
        <Skeleton className="h-3.5 w-12" />
      )}
    </span>
  );
}

function Swatch({ colour }: { colour: string }) {
  return <span className={cn("size-2.5 shrink-0 rounded-full", colour)} />;
}

function UsageLine({
  row,
  failed,
  nested,
}: {
  row: UsageRow;
  failed: boolean;
  nested?: boolean;
}) {
  const { colour, icon, name, size, folder } = row;

  return (
    <li className={cn("flex h-9 items-center gap-2.5", nested && "pl-5")}>
      <Swatch colour={colour} />
      {icon}
      <span className="min-w-0 flex-1 truncate">{name}</span>
      <Size bytes={size} failed={failed} />
      {folder ? (
        <IconButton
          label={t`Open the folder of ${name}`}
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
  const { instances, usage, logs, failed } = props;
  const [expanded, setExpanded] = useState(false);
  const modpacks = instanceRowsOf(props);
  const parts = partRowsOf(props);
  const allModpacks: UsageRow = {
    key: "modpacks",
    colour: MODPACKS_COLOUR,
    icon: null,
    name: t`Instances`,
    size: sumOf(modpacks),
    folder: null,
  };
  const segments = expanded ? [...modpacks, ...parts] : [allModpacks, ...parts];
  const total = usage && logs ? usage.total + logs.total : null;
  const Chevron = expanded ? ChevronUp : ChevronDown;

  return (
    <div className="flex flex-col gap-3">
      <div className="flex h-9 items-center gap-2.5">
        <span className="min-w-0 flex-1 font-medium">{t`Total`}</span>
        <Size bytes={total} failed={failed} />
        <span className="size-7 shrink-0" />
      </div>
      {total === null && !failed ? (
        <Skeleton className="h-2.5 w-full rounded-full" />
      ) : (
        <div className="bg-muted flex h-2.5 overflow-hidden rounded-full">
          {total !== null &&
            total > 0 &&
            segments.map(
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
        <li className="-mx-2">
          <Row
            className="h-9 w-full gap-2.5 px-2"
            aria-expanded={expanded}
            onClick={() => setExpanded((now) => !now)}
          >
            <Swatch colour={MODPACKS_COLOUR} />
            <PartIcon icon={Boxes} />
            <span className="flex min-w-0 flex-1 items-center gap-1.5">
              <span className="truncate">{t`Instances`}</span>
              {instances && <Count>{instances.length}</Count>}
            </span>
            <Size bytes={allModpacks.size} failed={failed} />
            <span className="text-muted-foreground flex size-7 shrink-0 items-center justify-center [&_svg]:size-4">
              <Chevron />
            </span>
          </Row>
        </li>
        {expanded &&
          modpacks.map((row) => (
            <UsageLine key={row.key} row={row} failed={failed} nested />
          ))}
        {parts.map((row) => (
          <UsageLine key={row.key} row={row} failed={failed} />
        ))}
      </ul>
    </div>
  );
}
