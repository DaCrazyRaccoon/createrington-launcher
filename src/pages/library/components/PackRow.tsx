import type { ReactNode } from "react";
import { Skeleton } from "@createrington/ui";
import { Check, LoaderCircle } from "lucide-react";
import { ContentIcon } from "@/components/content-tiles";
import { ListRow } from "@/components/ui/list-row";
import { Muted } from "@/components/ui/muted";

const LOADING_ROWS = 7;
const ROW = "grid-cols-[minmax(0,1fr)_7.5rem_8.5rem]";

export function InLibrary() {
  return (
    <Muted>
      <Check className="text-success size-3.5" />
      In library
    </Muted>
  );
}

export function Installing() {
  return (
    <Muted>
      <LoaderCircle className="size-3.5 animate-spin" />
      Installing
    </Muted>
  );
}

export function PackRow({
  iconUrl,
  name,
  author,
  summary,
  middle,
  action,
  onOpen,
}: {
  iconUrl: string | null;
  name: string;
  author: string | null;
  summary: ReactNode;
  middle: ReactNode;
  action: ReactNode;
  onOpen?: () => void;
}) {
  return (
    <ListRow
      label={`Open the detail of ${name}`}
      className={ROW}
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
            {summary}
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

export function LoadingRows() {
  return (
    <div aria-busy="true">
      {Array.from({ length: LOADING_ROWS }, (_, index) => (
        <ListRow key={index} className={ROW}>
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
