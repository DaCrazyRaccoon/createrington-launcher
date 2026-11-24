import { useState, type ReactNode } from "react";
import { cn } from "@createrington/ui";
import { Package } from "lucide-react";
import { SummaryCard } from "@/components/ui/info-card";
import { Note } from "@/components/ui/note";
import { Pill } from "@/components/ui/pill";
import { StillImage } from "@/components/ui/still-image";
import {
  siteLabel,
  siteNamed,
  type ContentFile,
  type ContentSite,
  type Project,
  type ProjectSource,
} from "@/lib/contents";
import { sizeLabel } from "@/lib/format";

const SITE_DOT_CLASSES: Record<ContentSite, string> = {
  curseforge: "bg-[#f16436]",
  modrinth: "bg-[#1bd96a]",
};
const OTHER_SITE_DOT_CLASSES = "bg-muted-foreground";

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
    <StillImage
      src={src}
      alt=""
      draggable={false}
      className={cn("size-7 shrink-0 rounded-md object-cover", className)}
      onError={() => setFailed(failed + 1)}
    />
  );
}

export function SitePill({ site }: { site: ProjectSource }) {
  return <Pill tone={siteNamed(site) ?? "neutral"}>{siteLabel(site)}</Pill>;
}

export function SiteDot({ site }: { site: ProjectSource }) {
  const named = siteNamed(site);
  return (
    <span
      aria-hidden="true"
      className={cn(
        "size-2 shrink-0 rounded-full",
        named ? SITE_DOT_CLASSES[named] : OTHER_SITE_DOT_CLASSES,
      )}
    />
  );
}

export function SiteNote({
  site,
  children,
}: {
  site: ProjectSource;
  children: ReactNode;
}) {
  return (
    <Note tone={siteNamed(site) ?? "neutral"}>
      <SiteDot site={site} />
      {children}
    </Note>
  );
}

interface PlannedFileProps {
  project: Pick<Project, "name" | "author" | "iconUrl">;
  file: ContentFile;
}

export function PlannedFile({ project, file }: PlannedFileProps) {
  return (
    <SummaryCard
      icon={
        <ContentIcon
          key={project.iconUrl ?? ""}
          sources={[project.iconUrl]}
          className="size-9"
        />
      }
      name={project.name}
      aside={project.author}
      line={
        <>
          <SitePill site={file.source} />
          <span className="truncate">{file.fileName}</span>
          <span className="shrink-0 tabular-nums">{sizeLabel(file.size)}</span>
        </>
      }
    />
  );
}
