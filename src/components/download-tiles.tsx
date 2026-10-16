import { Badge, cn } from "@createrington/ui";
import {
  STATUS_LABELS,
  type DownloadKind,
  type DownloadStatus,
} from "@/lib/downloads";
import { ContentIcon } from "@/components/content-tiles";

const STATUS_CLASSES: Record<DownloadStatus, string> = {
  completed: "border-success/30 bg-success/10 text-success",
  cancelled: "border-input text-muted-foreground bg-white/6",
  failed: "border-destructive/35 bg-destructive/10 text-destructive",
  interrupted: "border-primary/30 bg-primary/15 text-primary",
};

interface DownloadIconProps {
  kind: DownloadKind;
  iconUrl: string | null;
  packIcon: string;
  className?: string;
}

export function DownloadIcon({
  kind,
  iconUrl,
  packIcon,
  className,
}: DownloadIconProps) {
  if (kind === "modpack") {
    return (
      <img
        src={packIcon}
        alt=""
        draggable={false}
        className={cn("size-7 shrink-0 rounded-md object-cover", className)}
      />
    );
  }
  return (
    <ContentIcon
      key={iconUrl ?? ""}
      sources={[iconUrl]}
      className={className}
    />
  );
}

export function StatusBadge({ status }: { status: DownloadStatus }) {
  return (
    <Badge variant="outline" className={cn("shrink-0", STATUS_CLASSES[status])}>
      {STATUS_LABELS[status]}
    </Badge>
  );
}
