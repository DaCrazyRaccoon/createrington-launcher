import type { DownloadKind } from "@/lib/downloads";
import { DownloadIcon } from "@/components/download-tiles";

export const EDGE_PADDING = 24;
export const ROW_HEIGHT = 53;
export const HEAD_CELL =
  "sticky top-0 z-10 bg-[color-mix(in_oklab,var(--muted)_50%,var(--card))] shadow-[inset_0_-1px_0_var(--border)]";

interface NameCellProps {
  kind: DownloadKind;
  iconUrl: string | null;
  name: string;
  detail: string;
}

export function NameCell({ kind, iconUrl, name, detail }: NameCellProps) {
  return (
    <div className="flex min-w-0 items-center gap-3">
      <DownloadIcon kind={kind} iconUrl={iconUrl} />
      <div className="flex min-w-0 flex-col">
        <span className="truncate font-medium">{name}</span>
        <span className="text-muted-foreground truncate text-xs leading-4">
          {detail}
        </span>
      </div>
    </div>
  );
}
