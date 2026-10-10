import { useState } from "react";
import { cn } from "@createrington/ui";
import { Package } from "lucide-react";
import { SITE_LABELS, type ContentSite } from "../lib/contents";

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
