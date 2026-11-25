import type { DownloadKind } from "@/lib/downloads";
import { DownloadIcon } from "@/components/download-tiles";

export const ROW_HEIGHT = 53;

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
