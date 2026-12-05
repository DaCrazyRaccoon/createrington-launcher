import type { ReactNode } from "react";
import { t } from "@lingui/core/macro";
import { Skeleton } from "@createrington/ui";
import { Download } from "lucide-react";
import { formatCount } from "@/lib/contents";
import { ContentIcon } from "@/components/content-tiles";
import { ListRow } from "@/components/ui/list-row";

interface Hit {
  iconUrl: string | null;
  name: string;
  author: string | null;
  summary: string | null;
  downloads: number;
}

const NARROW = "grid-cols-[minmax(0,1fr)_5.5rem_8.5rem]";
const WIDE = "grid-cols-[minmax(0,1fr)_7.5rem_8.5rem]";

export function ProjectRow({
  iconUrl,
  name,
  author,
  summary,
  failure = null,
  middle,
  action,
  wide = false,
  onOpen,
}: {
  iconUrl: string | null;
  name: string;
  author: string | null;
  summary: string | null;
  failure?: string | null;
  middle: ReactNode;
  action: ReactNode;
  wide?: boolean;
  onOpen?: () => void;
}) {
  return (
    <ListRow
      label={t`Open the detail of ${name}`}
      className={wide ? WIDE : NARROW}
      onOpen={onOpen}
    >
      <div className="flex min-w-0 items-center gap-3 pr-3 pl-5">
        <ContentIcon
          key={iconUrl ?? ""}
          sources={[iconUrl]}
          className="size-9"
        />
        <div className="flex min-w-0 flex-col">
          <span className="flex min-w-0 items-center gap-2 leading-[18px]">
            <span className="truncate font-medium">{name}</span>
            {author && (
              <span className="text-muted-foreground shrink-0 text-xs">
                {author}
              </span>
            )}
          </span>
          <span className="text-muted-foreground h-4 truncate text-xs leading-4">
            {failure ? (
              <span className="text-destructive">{failure}</span>
            ) : (
              summary
            )}
          </span>
        </div>
      </div>
      <div className="text-muted-foreground flex items-center justify-end gap-1 pr-3 text-[13px] whitespace-nowrap tabular-nums">
        {middle}
      </div>
      <div className="flex justify-end pr-5">{action}</div>
    </ListRow>
  );
}

export function HitRow({
  hit,
  failure,
  action,
  wide,
  onOpen,
}: {
  hit: Hit;
  failure?: string | null;
  action: ReactNode;
  wide?: boolean;
  onOpen: () => void;
}) {
  return (
    <ProjectRow
      iconUrl={hit.iconUrl}
      name={hit.name}
      author={hit.author}
      summary={hit.summary}
      failure={failure}
      middle={
        <>
          <Download className="size-3.5 shrink-0" />
          {formatCount(hit.downloads)}
        </>
      }
      action={action}
      wide={wide}
      onOpen={onOpen}
    />
  );
}

export function LoadingRows({
  rows,
  wide = false,
}: {
  rows: number;
  wide?: boolean;
}) {
  return (
    <div aria-busy="true">
      {Array.from({ length: rows }, (_, index) => (
        <ListRow key={index} className={wide ? WIDE : NARROW}>
          <div className="flex items-center gap-3 pr-3 pl-5">
            <Skeleton className="size-9 rounded-md" />
            <div className="flex flex-col gap-1.5">
              <Skeleton className="h-3.5 w-40" />
              <Skeleton className="h-3 w-64" />
            </div>
          </div>
          <div className="flex justify-end pr-3">
            <Skeleton className="h-3.5 w-10" />
          </div>
          <div className="flex justify-end pr-5">
            <Skeleton className="h-8 w-17" />
          </div>
        </ListRow>
      ))}
    </div>
  );
}
