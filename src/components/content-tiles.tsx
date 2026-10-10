import { useState } from "react";
import { cn } from "@createrington/ui";
import { Package } from "lucide-react";
import {
  formatSize,
  SITE_LABELS,
  type ContentFile,
  type ContentProject,
  type ContentSite,
} from "../lib/contents";

const SITE_CLASSES: Record<ContentSite, string> = {
  curseforge: "border-[#f16436]/40 bg-[#f16436]/15 text-[#f16436]",
  modrinth: "border-[#1bd96a]/35 bg-[#1bd96a]/12 text-[#1bd96a]",
};

interface TileProps {
  className?: string;
}

export function PackageTile({ className }: TileProps) {
  return (
    <span
      className={cn(
        "bg-muted text-muted-foreground flex size-7 shrink-0 items-center justify-center rounded-md",
        className,
      )}
    >
      <Package className="size-4" />
    </span>
  );
}

interface ContentIconProps extends TileProps {
  sources: (string | null)[];
}

export function ContentIcon({ sources, className }: ContentIconProps) {
  const usable = sources.filter((source): source is string => source !== null);
  const [failed, setFailed] = useState(0);
  const src = usable[failed];
  if (!src) return <PackageTile className={className} />;
  return (
    <img
      src={src}
      alt=""
      draggable={false}
      className={cn("size-7 shrink-0 rounded-md object-cover", className)}
      onError={() => setFailed(failed + 1)}
    />
  );
}

export function SitePill({ site }: { site: ContentSite }) {
  return (
    <span
      className={cn(
        "shrink-0 rounded-full border px-1.5 text-[10px] leading-4 font-medium",
        SITE_CLASSES[site],
      )}
    >
      {SITE_LABELS[site]}
    </span>
  );
}

interface PlannedFileProps {
  project: Pick<ContentProject, "name" | "author" | "iconUrl">;
  file: ContentFile;
}

export function PlannedFile({ project, file }: PlannedFileProps) {
  return (
    <div className="border-border bg-muted/40 flex items-center gap-3 rounded-lg border p-3 text-sm">
      <ContentIcon
        key={project.iconUrl ?? ""}
        sources={[project.iconUrl]}
        className="size-9"
      />
      <div className="flex min-w-0 flex-1 flex-col gap-0.5">
        <span className="flex min-w-0 items-center gap-2 leading-[18px]">
          <span className="truncate font-medium">{project.name}</span>
          {project.author && (
            <span className="text-muted-foreground shrink-0 text-xs">
              {project.author}
            </span>
          )}
        </span>
        <span className="text-muted-foreground flex min-w-0 items-center gap-2 text-xs leading-4">
          <SitePill site={file.source} />
          <span className="truncate">{file.fileName}</span>
          <span className="shrink-0 tabular-nums">{formatSize(file.size)}</span>
        </span>
      </div>
    </div>
  );
}
